"""Motor local opcional. Se ejecuta aislado con el intérprete elegido por el dueño."""
import json
import os
import sys
from pathlib import Path

os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1")
import torch
from diffusers import StableDiffusionPipeline

request = json.load(sys.stdin)
model = Path(sys.argv[1])
device = "mps" if torch.backends.mps.is_available() else "cpu"
pipe = StableDiffusionPipeline.from_pretrained(
    str(model), local_files_only=True, use_safetensors=True,
    torch_dtype=torch.float16 if device == "mps" else torch.float32,
)
if pipe.safety_checker is None:
    sys.exit(20)
pipe.enable_attention_slicing()
pipe.to(device)
with torch.inference_mode():
    output = pipe(
        prompt=request["prompt"], width=512, height=512,
        num_inference_steps=24, guidance_scale=7.5,
        generator=torch.Generator(device="cpu").manual_seed(request["seed"]),
    )
if output.nsfw_content_detected != [False]:
    sys.exit(21)
output.images[0].convert("RGB").save("layer.png")
