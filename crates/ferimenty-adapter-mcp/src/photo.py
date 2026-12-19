"""Motor local opcional. Se ejecuta aislado con el intérprete elegido por el dueño."""
import json
import os
import sys
from pathlib import Path

os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1")
import torch
from diffusers import StableDiffusionPipeline, DPMSolverMultistepScheduler

request = json.load(sys.stdin)
model = Path(sys.argv[1])
device = "mps" if torch.backends.mps.is_available() else "cpu"
background = request.get("background", False)
variant = "fp16" if (model / "unet/diffusion_pytorch_model.fp16.safetensors").is_file() else None
pipe = StableDiffusionPipeline.from_pretrained(
    str(model), local_files_only=True, use_safetensors=True, variant=variant,
    torch_dtype=torch.float16 if device == "mps" else torch.float32,
)
if pipe.safety_checker is None or pipe.feature_extractor is None:
    sys.exit(20)
pipe.enable_attention_slicing()
if background:
    pipe.scheduler = DPMSolverMultistepScheduler.from_config(pipe.scheduler.config)
if device == "mps":
    # Reservar Metal para la difusión. La decodificación y la revisión usan FP32.
    pipe.to(device)
    for module in pipe.unet.modules():
        if hasattr(module, "upcast_attention"):
            module.upcast_attention = True


def check_step(pipe, step, timestep, kwargs):
    if not torch.isfinite(kwargs["latents"]).all():
        sys.exit(22)
    return kwargs


width, height = request.get("size", [512, 512])
if (width, height) not in [(384, 640), (640, 384), (448, 576), (512, 512)]:
    sys.exit(22)
with torch.inference_mode():
    output = pipe(
        prompt=request["prompt"], width=width, height=height, output_type="latent",
        callback_on_step_end=check_step,
        negative_prompt=("people, person, human, character, animals, portrait, text, letters, watermark, logo, blurry, photograph" if background else None),
        num_inference_steps=16 if background else 24, guidance_scale=7.5,
        generator=torch.Generator(device="cpu").manual_seed(request["seed"]),
    )
    latents = output.images.cpu().float()
    if device == "mps":
        pipe.to("cpu")
        torch.mps.empty_cache()
    vae = pipe.vae.float()
    decoded = vae.decode(latents / vae.config.scaling_factor, return_dict=False)[0]
    if not torch.isfinite(decoded).all():
        sys.exit(22)
    pipe.safety_checker.float()
    checked, flagged = pipe.run_safety_checker(decoded, torch.device("cpu"), torch.float32)
    if flagged != [False]:
        sys.exit(21)
    image = pipe.image_processor.postprocess(checked, output_type="pil")[0].convert("RGB")
if background:
    if image.convert("L").getextrema()[1] - image.convert("L").getextrema()[0] < 20:
        sys.exit(22)
    image = image.quantize(colors=128, dither=0)
image.save("layer.png")
