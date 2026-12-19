//! Un fondo por lugar durante esta ejecución. Nunca se envía el guion al proceso.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Backgrounds(BTreeMap<String, Result<String, String>>);

pub(crate) fn prompt(scene: &SceneSpec) -> Option<String> {
    if scene.bg.local_png.is_some()
        || (scene.bg.assistance.is_none()
            && (scene.art.is_some()
                || scene.composition.as_ref().is_some_and(|c| {
                    matches!(
                        c.staging,
                        Some(
                            ferimenty_domain::Staging::Riding
                                | ferimenty_domain::Staging::Parked
                                | ferimenty_domain::Staging::OnSurface { .. }
                                | ferimenty_domain::Staging::LookingOut
                                | ferimenty_domain::Staging::StepsIntoDepth
                        )
                    )
                })
                || !ferimenty_scene::composition::is_composable(scene.template)))
    {
        return None;
    }
    let place = match scene.bg.scene.as_deref()? {
        "bosque" => {
            "a sunlit forest clearing, tall pines framing the edges, winding sandy trail in the center, lush moss, distant hills, golden shafts of light through leaves"
        }
        "biblioteca" => {
            "cozy empty library interior, tall wooden shelves full of colorful books framing the sides, warm window light, clear wooden floor in the foreground"
        }
        "calle" => {
            "quiet empty village street, colorful houses on both sides, morning sky, cobblestone road leading into the distance, clear pavement in the foreground"
        }
        "parque" => {
            "peaceful city park in spring, large trees, curving footpath, distant skyline and an open meadow in the foreground"
        }
        "montana" => {
            "alpine mountains in the distance, misty valley, bright open meadow in the foreground under a sunny blue sky"
        }
        "mar-abierto" => {
            "wide open ocean, calm rolling turquoise waves, high horizon, distant rocky islands, wispy clouds in the sky"
        }
        "bajo-agua" => {
            "underwater seascape, sunlight filtering through clear blue water, coral reef at the edges and sandy seabed"
        }
        _ => return None,
    };
    let (art, finish) = match scene.style_ref.as_str() {
        "simple-eficaz" => (
            "Beautiful children's storybook background illustration",
            "layered hand painted gouache, soft shapes",
        ),
        "comic-warm" => (
            "Comic book background illustration",
            "warm palette, bold ink contours, cel shading",
        ),
        "flat-night" => (
            "Nighttime editorial illustration",
            "midnight blue, angular shapes, moonlit, flat colors",
        ),
        _ => return None,
    };
    Some(format!(
        "{art}, {place}, {finish}, wide establishing shot, empty landscape"
    ))
}

pub(crate) async fn generate(
    inner: &Inner,
    engine: &dyn ferimenty_ports::LocalIllustrator,
    description: &str,
    aspect: ferimenty_domain::Aspect,
    cancel: &ferimenty_domain::CancelToken,
) -> Result<Result<String, String>, FerimentyError> {
    let _guard = inner.gate(tags::DIFFUSION).await?;
    Ok(
        match engine.backdrop(description, 42, aspect, cancel).await {
            Err(FerimentyError::Cancelled) => return Err(FerimentyError::Cancelled),
            Ok(data) if ferimenty_scene::local_backdrop_uri(&data).is_some() => Ok(data),
            Err(FerimentyError::Validation(report)) if !report.errors.is_empty() => {
                Err(report.errors[0].message.clone())
            }
            _ => Err("el motor no produjo un PNG válido".into()),
        },
    )
}

impl Backgrounds {
    pub(super) async fn apply(
        &mut self,
        ctx: &Ctx,
        p: &Project,
        works: &mut [Work],
        steps: &mut Steps,
    ) -> Result<bool, FerimentyError> {
        let Some(engine) = ctx.inner.illustrator_for(&p.ajustes) else {
            return Ok(false);
        };
        for work in works
            .iter_mut()
            .filter(|w| w.need_capture && w.allows_visual_review() && w.origin == SceneOrigin::Llm)
        {
            if ctx.cancelled() {
                return Ok(true);
            }
            let Some(spec) = &mut work.spec else { continue };
            let Some(description) = prompt(spec) else {
                continue;
            };
            // El estilo y formato son comunes a todos los planos de este proyecto.
            if !self.0.contains_key(&description) {
                steps.total += 1;
                steps
                    .next(
                        ctx,
                        format!(
                            "Ilustrando el fondo local de {}",
                            spec.bg.scene.as_deref().unwrap_or_default()
                        ),
                        &p.beats[work.idx].id,
                    )
                    .await;
                let png = match generate(
                    &ctx.inner,
                    engine.as_ref(),
                    &description,
                    spec.aspect,
                    &ctx.cancel,
                )
                .await
                {
                    Err(FerimentyError::Cancelled) => return Ok(true),
                    result => result?,
                };
                self.0.insert(description.clone(), png);
            }
            match &self.0[&description] {
                Ok(png) => spec.bg.local_png = Some(png.clone()),
                Err(reason) => work.report.warnings.push(issue(
                    "diffusion_unavailable",
                    "/bg",
                    format!("Se conservó el fondo vectorial porque {reason}."),
                    Some("Comprueba el modelo y el entorno de difusión local."),
                )),
            }
        }
        Ok(false)
    }
}
