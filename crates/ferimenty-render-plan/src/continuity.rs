//! Continuidad entre planos locales. Los índices se refieren al montaje original.
//! Las decisiones no modifican el proyecto ni dependen del orden de captura.
use crate::MotionPlan;
use ferimenty_domain::{SceneSpec, Staging, TransitionKind};

pub struct Shot<'a> {
    pub scene: &'a SceneSpec,
    pub names: &'a [String],
    pub seconds: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Cut {
    source: usize,
    offset: f32,
    span: f32,
    hold: bool,
    expressions: Vec<String>,
    continued: Vec<bool>,
}

fn stage(s: &SceneSpec) -> Option<Staging> {
    s.composition.as_ref()?.staging
}

fn local(s: &SceneSpec) -> bool {
    matches!(s.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        && s.art.is_none()
        && s.fragment.is_none()
        && s.bg.scene.is_some()
        && s.composition
            .as_ref()
            .is_some_and(|c| c.note_number.is_none())
        && !s.cast.is_empty()
        && matches!(
            stage(s),
            None | Some(
                Staging::OpenDoor
                    | Staging::PickUp
                    | Staging::ClimbStairs
                    | Staging::SitDown
                    | Staging::Hammer
                    | Staging::Handoff
                    | Staging::Embrace
                    | Staging::Presenting
                    | Staging::Facing
            )
        )
}

fn compatible(a: &Shot<'_>, b: &Shot<'_>) -> bool {
    let (s, t) = (a.scene, b.scene);
    local(s)
        && local(t)
        && t.transition_in.kind == TransitionKind::Cut
        && s.style_ref == t.style_ref
        && s.aspect == t.aspect
        && s.viewpoint == t.viewpoint
        && s.atmosphere == t.atmosphere
        && s.template == t.template
        && s.bg.scene == t.bg.scene
        && s.bg.local_png == t.bg.local_png
        && a.names == b.names
        && s.cast.len() == t.cast.len()
        && s.cast
            .iter()
            .zip(&t.cast)
            .all(|(x, y)| x.id == y.id && x.look == y.look && x.outfit == y.outfit)
}

fn idle(s: &SceneSpec) -> bool {
    stage(s).is_none()
        && s.cast
            .iter()
            .all(|c| matches!(c.pose.as_str(), "front" | "neutral" | "parado"))
}

fn same_action(a: &SceneSpec, b: &SceneSpec) -> bool {
    stage(a) == stage(b) && a.cast.iter().zip(&b.cast).all(|(x, y)| x.pose == y.pose)
}

/// Separa los cortes incompatibles y calcula una sola trayectoria para acciones consecutivas.
pub fn link_shots(shots: &[Option<Shot<'_>>]) -> Vec<Cut> {
    let mut result: Vec<_> = (0..shots.len())
        .map(|source| Cut {
            source,
            ..Default::default()
        })
        .collect();
    let mut start = 0;
    while start < shots.len() {
        let Some(first) = &shots[start] else {
            start += 1;
            continue;
        };
        let base = first.scene;
        let mut end = start + 1;
        let mut span = first.seconds;
        let mut resting = false;
        while let Some(Some(next)) = shots.get(end) {
            let t = next.scene;
            if !compatible(first, next) {
                break;
            }
            let carry = matches!(
                stage(base),
                Some(Staging::PickUp | Staging::Handoff | Staging::Presenting)
            );
            if base.props != t.props && !(carry && t.props.is_empty() && idle(t)) {
                break;
            }
            if !same_action(base, t) {
                let can_hold = stage(base).is_some()
                    || (base.cast.len() == 1
                        && matches!(base.cast[0].pose.as_str(), "marcha" | "corre" | "entrando"));
                if !idle(t) || !can_hold {
                    break;
                }
                resting = true;
            } else if resting {
                break;
            }
            if !resting {
                span += next.seconds;
            }
            result[end].hold = resting;
            end += 1;
        }
        if end > start + 1 {
            let mut offset = 0.;
            let mut expressions: Vec<_> = base.cast.iter().map(|a| a.expression.clone()).collect();
            for i in start..end {
                let Some(shot) = &shots[i] else {
                    break;
                };
                let cut = &mut result[i];
                cut.source = start;
                cut.offset = offset;
                cut.span = span;
                for (last, actor) in expressions.iter_mut().zip(&shot.scene.cast) {
                    let keep = actor.expression == "neutral" || *last == actor.expression;
                    if !keep {
                        *last = actor.expression.clone();
                    }
                    cut.continued.push(i != start && keep);
                }
                cut.expressions = expressions.clone();
                offset += shot.seconds;
            }
        }
        start = end;
    }
    result
}

impl Cut {
    pub fn source(&self) -> usize {
        self.source
    }
    pub fn linked(&self) -> bool {
        self.span > 0.
    }
    /// Sólo se copia la puesta en escena. El texto, la voz y la cámara siguen siendo del plano actual.
    pub fn apply(&self, base: &SceneSpec, scene: &mut SceneSpec) {
        if !self.linked() {
            return;
        }
        if !base.atmosphere.is_empty() {
            scene.seed = base.seed;
        }
        scene.cast.clone_from(&base.cast);
        for (actor, expr) in scene.cast.iter_mut().zip(&self.expressions) {
            actor.expression.clone_from(expr);
        }
        scene.props.clone_from(&base.props);
        // Un cambio de escala del plano puede ser intencional.
        if let (Some(current), Some(previous)) = (&mut scene.composition, &base.composition) {
            current.anchor = previous.anchor;
            current.staging = previous.staging;
        }
    }
    pub fn time(&self, plan: &mut MotionPlan) {
        if self.linked() {
            plan.cut = Some(
                serde_json::json!({"offset":self.offset,"span":self.span,"hold":self.hold,"continued":self.continued}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::PropRef;
    fn scene() -> SceneSpec {
        let mut s: SceneSpec = serde_json::from_str(include_str!(
            "../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        s.cast[0].pose = "marcha".into();
        s
    }
    fn shot(scene: &SceneSpec) -> Option<Shot<'_>> {
        Some(Shot {
            scene,
            names: &[],
            seconds: 2.,
        })
    }
    #[test]
    fn weather_keeps_its_seed_and_changes_of_direction_break_the_link() {
        let mut a = scene();
        a.atmosphere.push(ferimenty_domain::AmbientEffect::Rain);
        let mut b = a.clone();
        b.seed = 42;
        let links = link_shots(&[shot(&a), shot(&b)]);
        links[1].apply(&a, &mut b);
        assert_eq!(a.seed, b.seed);
        b.viewpoint = Some(ferimenty_domain::FigureView::Back);
        assert!(!link_shots(&[shot(&a), shot(&b)])[1].linked());
    }

    #[test]
    fn continuous_walk_has_one_clock_and_can_be_previewed_out_of_order() {
        let a = scene();
        let mut b = a.clone();
        b.cast[0].expression = "neutral".into();
        b.cast[0].slot = "right".into();
        let mut second = shot(&b).unwrap();
        second.seconds = 3.;
        let shots = [shot(&a), Some(second)];
        let links = link_shots(&shots);
        assert_eq!(links[0].span, 5.);
        assert_eq!(links[1].offset, 2.);
        assert!(!links[1].hold);
        let mut copy = b.clone();
        links[1].apply(&a, &mut copy);
        assert_eq!(copy.cast, a.cast);
        assert_ne!(b.cast, copy.cast);
        let mut p = crate::motion_for_spec(&copy, 3., None);
        links[1].time(&mut p);
        assert_eq!(p.duration_s, 3.);
        assert_eq!(p.cut.unwrap()["offset"], 2.);
    }

    #[test]
    fn retains_pickup_at_rest_but_stops_for_an_explicit_change() {
        let mut a = scene();
        a.composition.as_mut().unwrap().staging = Some(Staging::PickUp);
        a.props.push(PropRef {
            id: "ic-gift".into(),
            slot: "below-right".into(),
            tint: Some("rojo".into()),
            count: None,
            size: None,
            faces: None,
        });
        let mut b = scene();
        b.cast[0].pose = "front".into();
        b.cast[0].expression = "sad".into();
        let mut c = b.clone();
        c.props.push(PropRef {
            id: "ic-key".into(),
            slot: "below-right".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        });
        let links = link_shots(&[shot(&a), shot(&b), shot(&c)]);
        assert!(links[1].hold);
        assert_eq!(links[0].span, 2.);
        assert!(!links[2].linked());
        links[1].apply(&a, &mut b);
        assert_eq!(stage(&b), Some(Staging::PickUp));
        assert_eq!(b.props, a.props);
        assert_eq!(b.cast[0].expression, "sad");
    }

    #[test]
    fn never_links_different_people_places_or_an_intervening_manual_scene() {
        let a = scene();
        let mut b = a.clone();
        b.bg.scene = Some("calle".into());
        assert!(!link_shots(&[shot(&a), shot(&b)])[1].linked());
        b = a.clone();
        b.transition_in.kind = TransitionKind::Fade;
        assert!(!link_shots(&[shot(&a), shot(&b)])[1].linked());
        assert!(!link_shots(&[shot(&a), None, shot(&a)])[2].linked());
        let names = ["otra".into()];
        let mut other = shot(&a).unwrap();
        other.names = &names;
        assert!(!link_shots(&[shot(&a), Some(other)])[1].linked());
    }
}
