//! Contact-driven skeletons. All joint positions are recovered from a beat and its local time.
use super::cinema::{Look, Travel};
use super::{Action, Beat, Stage, body, side};
use crate::{
    design::Actor,
    scene::{Shape::*, ease},
};
use glam::{Quat as Q, Vec3 as V};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

const INK: &str = "#242639";
const LIGHT: &str = "#fff3da";
const GOLD: &str = "#ffa736";
const FLOOR: f32 = -1.05;

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Human,
    Quadruped,
    Bird,
    Dragon,
    Biped,
}
#[derive(Deserialize, Serialize, Clone, Copy, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anatomy {
    kind: Kind,
    legs: u8,
    torso: u8,
    tail: u8,
    wings: u8,
}
impl Anatomy {
    pub(crate) fn validate(self) -> Result<Self, String> {
        if !(80..=120).contains(&self.legs)
            || !(80..=120).contains(&self.torso)
            || self.tail > 100
            || self.wings > 100
        {
            return Err("anatomy: legs/torso 80..120, tail/wings 0..100".into());
        }
        Ok(self)
    }
    fn four(self) -> bool {
        matches!(self.kind, Kind::Quadruped | Kind::Dragon)
    }
    fn hands(self) -> bool {
        matches!(self.kind, Kind::Human | Kind::Biped)
    }
    pub(super) fn home(self) -> f32 {
        if self.four() {
            0.66 + 0.46 * self.length()
        } else {
            0.91
        }
    }
    pub(super) fn start(self) -> f32 {
        if self.four() { 1.53 } else { 1.67 }
    }
    pub(super) fn prepare_flight(&mut self) {
        if self.wings == 0 && matches!(self.kind, Kind::Bird | Kind::Dragon) {
            self.wings = 80;
        }
    }
    pub(super) fn can_fly(self) -> bool {
        self.wings > 0
    }
    fn length(self) -> f32 {
        self.torso as f32 * 0.01
    }
    fn stride(self) -> f32 {
        self.legs as f32 * 0.01
    }
}

pub(super) struct Pose {
    rig: Anatomy,
    b: Beat,
    i: usize,
    u: f32,
    root: V,
    head: V,
    face: Q,
    lift: f32,
    walk: bool,
    travel: Travel,
    turn: Q,
}
fn joint(a: V, b: V, guide: V, length: f32) -> V {
    let d = b - a;
    let axis = d.normalize_or_zero();
    let bend = (guide - axis * axis.dot(guide)).normalize_or_zero();
    (a + b) * 0.5 + bend * (length * length - d.length_squared() * 0.25).max(0.).sqrt()
}
impl Pose {
    pub(super) fn new(rig: Anatomy, b: Beat, i: usize, u: f32) -> Self {
        let active = b.actor == i;
        let walk = active && b.action == Action::Walk;
        let motion = body(b, i, u);
        let pulse = (PI * u).sin().powi(2);
        let lift = if active && b.action == Action::Fly {
            pulse * (0.73 + 0.055 * (TAU * 4. * u).sin())
        } else if active && b.action == Action::Jump {
            (motion.y + 0.49).max(0.)
        } else {
            0.
        };
        let (height, neck, offset) = match rig.kind {
            Kind::Human => (0.97, 0.656, 0.),
            Kind::Biped => (0.75, 0.65, 0.),
            Kind::Bird => (0.61, 0.456, 0.18),
            Kind::Dragon => (0.635, 0.51, 0.46),
            Kind::Quadruped => (0.595, 0.38, 0.455),
        };
        let mut root = V::new(motion.x, FLOOR + height + (rig.stride() - 1.) * 0.49, 0.);
        root.y += if active && b.action == Action::Fly {
            lift
        } else {
            motion.y + 0.49
        };
        let inward = -side(i);
        // Load the planted leg before reaching. Feet stay on the ground.
        let shift = match b.action {
            Action::Give => 0.125 * pulse * (1. - side(i) * (u - 0.5)),
            Action::HighFive => 0.105 * pulse,
            Action::Walk if active => 0.042 * (TAU * 2. * u).sin() * pulse,
            _ => 0.,
        };
        root.x += inward * shift;
        root.y -= shift.abs() * 0.26;
        let wave = active && b.action == Action::Wave;
        let tilt = 0.048 * (TAU * u * 2. + i as f32 * 1.37).sin() * pulse
            + if active && b.action == Action::Nod {
                0.35 * (TAU * u).sin() * pulse
            } else if b.action == Action::Give {
                0.12 * pulse
            } else {
                0.
            };
        let yaw = if rig.hands() { 0.36 } else { 0.78 };
        let face = Q::from_rotation_y(inward * yaw)
            * Q::from_rotation_x(tilt)
            * Q::from_rotation_z(if wave { 0.16 * pulse * inward } else { 0. });
        let head = root
            + V::new(
                inward * (offset * rig.length() + shift * 0.33),
                neck * rig.length(),
                0.09,
            );
        Self {
            rig,
            b,
            i,
            u,
            root,
            face,
            head,
            lift,
            walk,
            travel: Travel::default(),
            turn: Q::IDENTITY,
        }
    }
    pub(super) fn travel(mut self, t: Travel) -> Self {
        self.travel = t;
        self.turn = t.turn(self.i, self.rig.four());
        if t.delta != 0. {
            self.walk = true;
            let bob = V::Y * 0.035 * (t.phase * t.steps() * PI).sin().powi(2);
            self.root += bob;
            self.head += bob;
        }
        self
    }
    pub(super) fn world(&self, p: V) -> V {
        self.root + self.turn * (p - self.root) + V::X * self.travel.x
    }
    pub(super) fn local(&self, p: V) -> V {
        self.root + self.turn.conjugate() * (p - self.root - V::X * self.travel.x)
    }
    pub(super) fn place(&self, solids: &mut [crate::scene::Solid]) {
        for s in solids {
            s.center = self.world(s.center);
            s.rot = self.turn * s.rot;
        }
    }
    pub(super) fn detail(&self, s: &mut Stage, a: &Actor, object: Option<V>, look: Look) {
        let v = V::new;
        let id = Q::IDENTITY;
        let h = self.head_at(object);
        let q = self.face;
        let p = self.root;
        match look {
            Look::Explorer | Look::Knight => {
                let armor = look == Look::Knight;
                let leather = if armor { "#475875" } else { "#883d29" };
                let cap = if armor { "#b6c4d9" } else { "#dc923a" };
                s.add(
                    Ball,
                    h + q * v(0., 0.33, -0.02),
                    v(0.425, 0.267, 0.402),
                    q,
                    cap,
                );
                s.add(
                    Cylinder,
                    h + q * v(0., 0.277, 0.),
                    v(0.431, 0.052, 0.414),
                    q,
                    leather,
                );
                if armor {
                    for j in -2..=2 {
                        s.add(
                            Box,
                            h + q * v(j as f32 * 0.06, 0.22, 0.425),
                            v(0.016, 0.052, 0.021),
                            q,
                            INK,
                        );
                    }
                    s.add(
                        Ball,
                        h + q * v(0., 0.584, -0.05),
                        v(0.06, 0.117, 0.245),
                        q,
                        "#e03d44",
                    );
                } else {
                    s.add(Ball, h + q * v(0., 0.213, 0.), v(0.52, 0.04, 0.495), q, cap);
                    s.add(
                        Rounded,
                        p + v(0., 0.06, -0.277),
                        v(0.265, 0.309, 0.139),
                        id,
                        leather,
                    );
                    s.add(
                        Cylinder,
                        p + v(0., 0.327, -0.31),
                        v(0.08, 0.302, 0.08),
                        Q::from_rotation_z(PI / 2.),
                        "#80b6aa",
                    );
                }
                for j in [-1., 1.] {
                    s.add(
                        Ball,
                        p + v(0.23 * j, 0.209, 0.),
                        v(0.132, 0.123, 0.14),
                        id,
                        cap,
                    );
                    s.add(
                        Box,
                        p + v(0.166 * j, 0.075, 0.282),
                        v(0.032, 0.192, 0.019),
                        Q::from_rotation_z(-j * 0.17),
                        leather,
                    );
                    s.ball(p + v(j * 0.16, 0.038, 0.308), 0.032, GOLD);
                }
                s.add(
                    Torus,
                    p + v(0., 0.289, 0.),
                    v(0.343, 0.213, 0.32),
                    id,
                    "#cf4334",
                );
                s.add(
                    Box,
                    p + v(0., -0.121, 0.296),
                    v(0.272, 0.046, 0.029),
                    id,
                    leather,
                );
                s.add(
                    Box,
                    p + v(0., -0.121, 0.326),
                    v(0.066, 0.05, 0.016),
                    id,
                    GOLD,
                );
            }
            Look::Fur | Look::Scales | Look::Feathers => {
                for j in [-1., 1.] {
                    if look == Look::Fur {
                        let ear = q * Q::from_rotation_z(-j * 0.44);
                        s.add(
                            Ball,
                            h + q * v(0.204 * j, 0.306, 0.),
                            v(0.104, 0.202, 0.078),
                            ear,
                            &a.skin,
                        );
                        s.add(
                            Ball,
                            h + q * v(0.204 * j, 0.316, 0.054),
                            v(0.063, 0.144, 0.038),
                            ear,
                            "#943e35",
                        );
                    }
                    for n in 0..3 {
                        let f = n as f32;
                        s.add(
                            Ball,
                            h + q * v(j * (0.213 + f * 0.027), -0.132 + f * 0.046, 0.132),
                            v(0.128, 0.046, 0.068),
                            q * Q::from_rotation_z(j * 0.39),
                            if look == Look::Fur { LIGHT } else { &a.suit },
                        );
                    }
                }
                for n in 0..8 {
                    let f = n as f32 / 7.;
                    let four = self.rig.four();
                    let center = if four {
                        v(
                            (f - 0.5) * 0.75 * self.rig.length(),
                            0.229 - 0.13 * (2. * f - 1.).powi(2),
                            0.107,
                        )
                    } else {
                        v(0.225 * (n % 2) as f32 - 0.113, 0.18 - f * 0.4, 0.192)
                    };
                    s.add(
                        Ball,
                        p + center,
                        v(0.084, 0.121, 0.068),
                        Q::from_rotation_z(-side(self.i) * 0.55),
                        if look == Look::Fur {
                            "#bc551f"
                        } else {
                            &a.suit
                        },
                    );
                }
            }
            Look::Plain => (),
        }
    }
    pub(super) fn portrait(&self) -> V {
        self.world(self.head)
    }
    fn snout(&self) -> V {
        self.face * V::new(0., -0.069, 0.44)
    }
    pub(super) fn grip(&self) -> V {
        if self.rig.hands() {
            self.root + V::new(-side(self.i) * 0.49, -0.1, 0.43)
        } else {
            self.head + self.snout() - V::X * side(self.i) * 0.13
        }
    }
    fn reach(&self) -> f32 {
        if self.b.action != Action::Give {
            return if self.b.owner == Some(self.i) { 1. } else { 0. };
        }
        if self.b.actor == self.i {
            1. - ease((self.u - 0.55) / 0.28)
        } else {
            ease((self.u - 0.17) / 0.28)
        }
    }
    fn high(&self) -> f32 {
        if self.b.action == Action::HighFive {
            ease(self.u.min(1. - self.u) / 0.42)
        } else {
            0.
        }
    }
    fn head_at(&self, prop: Option<V>) -> V {
        if self.rig.hands() {
            return self.head;
        }
        if let Some(center) = prop {
            self.head.lerp(
                center + V::X * side(self.i) * 0.13 - self.snout(),
                self.reach(),
            )
        } else if self.rig.kind == Kind::Bird {
            self.head.lerp(
                V::new(side(self.i) * 0.05, 0.14, 0.36) - self.snout(),
                self.high(),
            )
        } else {
            self.head
        }
    }
    fn foot(&self, pair: usize, j: usize) -> V {
        let mut x = self.b.start[self.i];
        let mut height = 0.;
        if self.walk && self.travel.delta == 0. {
            let first = (pair + j + self.i) % 2;
            for step in [first, first + 2] {
                let f = (4. * self.u - step as f32).clamp(0., 1.);
                x += 0.5 * (self.b.end[self.i] - self.b.start[self.i]) * ease(f);
                height += 0.11 * (PI * f).sin();
            }
        }
        let offset = if self.rig.four() {
            V::new(
                side(pair) * 0.32 * self.rig.length() + side(j) * 0.069,
                0.,
                side(j) * 0.154,
            )
        } else {
            V::new(side(j) * 0.146, 0., 0.045)
        };
        let tuck = (self.lift * 2.).min(1.);
        V::new(
            x,
            FLOOR + 0.071 + height + self.lift + tuck * 0.16,
            -tuck * 0.10,
        ) + offset
            + if self.travel.delta != 0. {
                self.turn.conjugate() * self.travel.foot((pair + j + self.i) % 2)
            } else {
                V::ZERO
            }
    }
    fn legs(&self, s: &mut Stage, a: &Actor) {
        let r = self.rig;
        let bird = r.kind == Kind::Bird;
        let human = r.kind == Kind::Human;
        let radius = if bird {
            0.034
        } else if r.four() {
            0.07
        } else {
            0.085
        };
        let leg_color = if bird {
            GOLD
        } else if human {
            INK
        } else {
            &a.skin
        };
        for pair in 0..if r.four() { 2 } else { 1 } {
            for j in 0..2 {
                let mut foot = self.foot(pair, j);
                let hip = self.root
                    + if r.four() {
                        V::new(
                            side(pair) * 0.294 * r.length() + side(j) * 0.055,
                            -0.065,
                            side(j) * 0.15,
                        )
                    } else {
                        V::new(
                            side(j) * 0.132,
                            if bird { -0.20 } else { -0.282 * r.length() },
                            0.,
                        )
                    };
                let front = side(pair) != side(self.i);
                if r.four() && front && j == 1 {
                    let wave = if self.b.actor == self.i && self.b.action == Action::Wave {
                        (PI * self.u).sin().powi(2)
                    } else {
                        0.
                    };
                    foot = foot.lerp(
                        hip + V::new(
                            -side(self.i) * 0.29,
                            0.19 + 0.065 * (TAU * 3. * self.u).sin(),
                            0.12,
                        ),
                        wave,
                    );
                    foot = foot.lerp(V::new(side(self.i) * 0.09, 0.14, 0.36), self.high());
                }
                let guide = if r.four() {
                    V::X * side(self.i) * if front { 1. } else { -1. }
                } else {
                    V::Z
                };
                let length = match r.kind {
                    Kind::Human => 0.332,
                    Kind::Bird => 0.184,
                    Kind::Dragon => 0.261,
                    _ => 0.24,
                } * r.stride();
                let knee = joint(hip, foot, guide, length);
                s.limb(hip, knee, radius, leg_color);
                s.limb(knee, foot, radius * 0.87, leg_color);
                s.ball(knee, radius * 0.91, leg_color);
                if human {
                    let ankle = foot.lerp(knee, 0.23);
                    s.add(
                        Ball,
                        ankle,
                        V::new(0.078, 0.044, 0.078),
                        Q::from_rotation_arc(V::Y, (knee - foot).normalize_or_zero()),
                        LIGHT,
                    );
                    s.add(
                        Ball,
                        foot + V::new(0., -0.04, 0.008),
                        V::new(0.111, 0.03, 0.172),
                        Q::IDENTITY,
                        "#596178",
                    );
                }
                s.add(
                    Ball,
                    foot,
                    V::new(
                        if r.four() { 0.122 } else { 0.105 },
                        0.071,
                        if r.four() { 0.088 } else { 0.164 },
                    ),
                    Q::IDENTITY,
                    if bird {
                        GOLD
                    } else if human {
                        INK
                    } else {
                        LIGHT
                    },
                );
            }
        }
    }
    fn arms(&self, s: &mut Stage, a: &Actor, prop: Option<V>) {
        let r = self.rig;
        for outer in [false, true] {
            let dir = if outer { side(self.i) } else { -side(self.i) };
            let shoulder = self.root + V::new(dir * 0.235, 0.196 * r.length(), 0.);
            let swing = if self.walk {
                let phase = if self.travel.delta == 0. {
                    4. * self.u
                } else {
                    self.travel.phase * self.travel.steps()
                };
                dir * 0.21 * (PI * phase).sin()
            } else {
                0.
            };
            let mut hand = shoulder
                + V::new(
                    dir * 0.10,
                    -0.60 * r.length() + swing.abs() * 0.26,
                    0.12 + swing,
                );
            if outer && self.b.action == Action::Give {
                hand += V::new(dir * 0.119, 0.14, -0.159) * (PI * self.u).sin().powi(2);
            }
            if outer && self.b.actor == self.i && self.b.action == Action::Wave {
                let f = ease(self.u.min(1. - self.u) / 0.22);
                let angle = 0.65 + 0.28 * (TAU * 3. * self.u).sin();
                hand = hand.lerp(
                    shoulder + V::new(dir * angle.sin(), angle.cos(), 0.25) * 0.61,
                    f,
                ) + V::X * dir * (0.33 * (PI * f).sin());
            }
            if !outer {
                hand = if let Some(c) = prop {
                    let grip = V::new(-dir, -0.21, 0.).normalize();
                    let desired = hand.lerp(c + grip * 0.272, self.reach());
                    let delta = desired - c;
                    if delta.length_squared() < 0.272_f32.powi(2) {
                        c + delta.try_normalize().unwrap_or(grip) * 0.272
                    } else {
                        desired
                    }
                } else {
                    hand.lerp(V::new(dir * (-0.098), 0.14, 0.36), self.high())
                };
            }
            // Preserve the hand target. A moving clavicle absorbs excess reach.
            let span = hand - shoulder;
            let shift = (span.length() - 0.657 * r.length()).max(0.);
            let socket = shoulder + span.normalize_or_zero() * shift;
            if shift > 0.001 {
                s.limb(shoulder, socket, 0.089, &a.suit);
            }
            s.ball(socket, 0.093, &a.suit);
            let shoulder = socket;
            let elbow = joint(
                shoulder,
                hand,
                V::new(dir * 0.45, -1., -0.65),
                0.334 * r.length(),
            );
            s.limb(shoulder, elbow, 0.082, &a.suit);
            s.limb(elbow, hand, 0.066, &a.skin);
            s.ball(elbow, 0.077, &a.suit);
            let wrist = hand.lerp(elbow, 0.28);
            s.ball(wrist, 0.071, &a.skin);
            s.ball(hand, 0.098, &a.skin);
            let grip = if !outer && prop.is_some() {
                self.reach()
            } else {
                0.
            };
            let raise = if outer && self.b.actor == self.i && self.b.action == Action::Wave {
                ease(self.u.min(1. - self.u) / 0.22)
            } else if !outer {
                self.high()
            } else {
                0.
            };
            s.ball(
                hand + V::new(dir * (0.08 * grip - 0.048), 0.057, 0.059),
                0.041,
                &a.skin,
            );
            for j in -1..=1 {
                let x = j as f32;
                let offset = V::new(
                    x * 0.045,
                    (2. * raise - 1.) * (0.088 - 0.013 * x.abs()),
                    0.033,
                )
                .lerp(
                    V::new(dir * (0.094 - 0.014 * x.abs()), 0.047 * x, 0.084),
                    grip,
                );
                s.add(
                    Ball,
                    hand + offset,
                    V::new(0.025, 0.05, 0.03),
                    Q::from_rotation_z(-dir * grip * 1.2),
                    &a.skin,
                );
            }
            if r.kind == Kind::Human {
                let axis = (hand - elbow).normalize_or_zero();
                s.add(
                    Cylinder,
                    wrist,
                    V::new(0.074, 0.024, 0.074),
                    Q::from_rotation_arc(V::Y, axis),
                    LIGHT,
                );
            }
        }
    }
    fn tail(&self, s: &mut Stage, a: &Actor) {
        let sign = side(self.i);
        let r = self.rig;
        let mut p = self.root
            + V::new(
                sign * if r.four() { 0.37 * r.length() } else { 0.17 },
                -0.07,
                -0.11,
            );
        let speed = if self.walk { 2. } else { 1. };
        for i in 0..7 {
            let f = i as f32 / 7.;
            let phase = TAU * speed * self.u - f * 2.2;
            let delta = V::new(
                sign * (1. - f * 0.66),
                0.08 + f * 1.2 + 0.32 * phase.sin(),
                -0.18 + 0.53 * phase.cos(),
            );
            let tip = p + delta.normalize() * (r.tail as f32 * 0.00134);
            s.limb(
                p,
                tip,
                if r.kind == Kind::Dragon {
                    0.106 - f * 0.094
                } else {
                    0.063 + 0.048 * (PI * f).sin()
                },
                if i > 4 { LIGHT } else { &a.skin },
            );
            p = tip
        }
    }
    fn wings(&self, s: &mut Stage, a: &Actor) {
        let color = a.wing_color.as_deref().unwrap_or(&a.suit);
        let full_span = 0.34 + self.rig.wings as f32 * 0.005;
        let fly = self.b.action == Action::Fly && self.b.actor == self.i;
        let wave = self.b.action == Action::Wave && self.b.actor == self.i;
        for j in 0..2 {
            let sign = side(j);
            let active = fly || (wave && sign == side(self.i));
            let opening = if active {
                ease(self.u.min(1. - self.u) / 0.2)
            } else {
                0.
            };
            let folded = if self.rig.kind == Kind::Dragon {
                0.79
            } else {
                0.40
            };
            let span = full_span * (folded + (1. - folded) * opening);
            let flap = (TAU * 4. * self.u).sin();
            let angle = if self.rig.kind == Kind::Dragon {
                0.85
            } else {
                -0.97
            };
            let angle = angle * (1. - opening) + opening * (0.36 + 0.72 * flap);
            let dragon = self.rig.kind == Kind::Dragon;
            let base = self.root
                + if dragon {
                    V::new(sign * 0.125, 0.18, -0.09)
                } else {
                    V::new(sign * 0.20, 0.102, -0.141)
                };
            let wrist = base + V::new(sign * angle.cos(), angle.sin(), -0.19) * (span * 0.57);
            if dragon {
                // Fold towards the tail. Spread two fans of membrane on takeoff.
                let back = side(self.i);
                let fold = V::new(
                    back * (0.28 + 0.13 * sign),
                    0.78 + 0.18 * sign,
                    -0.15 * sign,
                );
                let wrist = (base + fold * span).lerp(wrist, opening);
                s.limb(base, wrist, 0.052, color);
                for n in 0..9 {
                    let f = n as f32 / 8.;
                    let ray = angle + 0.14 - 1.48 * f;
                    let folded = V::new(back * (0.72 - 0.58 * f), -0.1 - 0.76 * f, 0.);
                    let spread = V::new(sign * ray.cos(), ray.sin(), -0.12 * f);
                    let d =
                        folded.lerp(spread, opening) * span * (0.75 + 0.08 * (f * TAU * 2.).cos());
                    s.add(
                        Ball,
                        wrist + d * 0.45,
                        V::new(0.079, d.length() * 0.57, 0.037),
                        Q::from_rotation_arc(V::Y, d.normalize_or(V::X)),
                        color,
                    );
                    if n % 4 == 0 {
                        s.limb(wrist, wrist + d, 0.023, &a.skin);
                    }
                }
                continue;
            }
            s.limb(base, wrist, 0.077, color);
            for n in 0..5 {
                let f = n as f32 / 4.;
                let ray = angle - 0.81 * f + 0.20 * opening;
                let tip = wrist
                    + V::new(sign * ray.cos(), ray.sin(), 0.22 * f) * span * (0.67 - 0.19 * f);
                let d = tip - wrist;
                s.add(
                    Ball,
                    (tip + wrist) * 0.5,
                    V::new(0.084, d.length() * 0.65, 0.064),
                    Q::from_rotation_arc(V::Y, d.normalize()),
                    if n == 0 { &a.skin } else { color },
                );
            }
        }
    }
    pub(super) fn draw(
        &self,
        s: &mut Stage,
        a: &Actor,
        prop: Option<V>,
        expr: super::acting::Expression,
    ) {
        let r = self.rig;
        let v = V::new;
        let id = Q::IDENTITY;
        let human = r.kind == Kind::Human;
        let bird = r.kind == Kind::Bird;
        let head = self.head_at(prop);
        let face = self.face;
        let size = if r.four() {
            v(0.486 * r.length(), 0.258, 0.245)
        } else {
            v(0.28, 0.374 * r.length(), 0.248)
        };
        s.add(
            a.body,
            self.root,
            size,
            id,
            if r.four() || bird { &a.skin } else { &a.suit },
        );
        if human {
            if matches!(a.body, Ball) {
                s.add(
                    Ball,
                    self.root - v(0., 0.302 * r.length(), 0.),
                    v(0.235, 0.134, 0.184),
                    id,
                    INK,
                );
                for sign in [-1., 1.] {
                    s.add(
                        Ball,
                        self.root + v(sign * 0.154, 0.16 * r.length(), 0.),
                        v(0.145, 0.143, 0.167),
                        Q::from_rotation_z(sign * 0.39),
                        &a.suit,
                    );
                    s.add(
                        Ball,
                        self.root + v(sign * 0.096, 0.218 * r.length(), 0.158),
                        v(0.049, 0.093, 0.022),
                        Q::from_rotation_z(-sign * 0.55),
                        LIGHT,
                    );
                }
            }
            let z = if matches!(a.body, Ball) { 0.243 } else { 0.252 };
            for i in -1..=1 {
                let y = i as f32 * 0.134;
                let dz = if matches!(a.body, Ball) {
                    z * (1. - (y / 0.374).powi(2)).sqrt()
                } else {
                    z
                };
                s.add(
                    Ball,
                    self.root + v(0., y * r.length(), dz),
                    v(0.026, 0.026, 0.012),
                    id,
                    GOLD,
                );
            }
            for x in [-1., 1.] {
                s.add(
                    Brick,
                    self.root
                        + v(
                            x * 0.074,
                            0.255 * r.length(),
                            if matches!(a.body, Ball) { 0.163 } else { 0.233 },
                        ),
                    v(0.079, 0.05, 0.023),
                    Q::from_rotation_z(x * 0.52),
                    LIGHT,
                );
            }
            // Layer the collar and hem over the torso, respecting its proportions.
            for (height, radius) in [(0.303, 0.17), (-0.258, 0.258)] {
                s.add(
                    Ball,
                    self.root + V::Y * height * r.length(),
                    v(radius, 0.054, radius * 0.87),
                    id,
                    if height > 0. { LIGHT } else { INK },
                );
            }
        }
        self.legs(s, a);
        if r.tail > 0 {
            self.tail(s, a)
        }
        if r.can_fly() {
            self.wings(s, a)
        }
        if r.hands() {
            self.arms(s, a, prop)
        }
        let neck = self.root
            + v(
                if r.four() {
                    -side(self.i) * 0.302 * r.length()
                } else {
                    0.
                },
                0.17,
                0.,
            );
        s.limb(neck, head, if human { 0.106 } else { 0.155 }, &a.skin);
        if r.four() {
            s.add(
                Torus,
                neck + 0.4 * (head - neck),
                v(0.238, 0.164, 0.238),
                Q::from_rotation_z(side(self.i) * 0.48),
                &a.suit,
            )
        }
        let hr = if human {
            0.365
        } else if bird {
            0.28
        } else {
            0.316
        };
        s.add(a.head, head, v(hr, hr * 1.045, hr * 0.94), face, &a.skin);
        if human {
            let hair = a.hair.as_deref().unwrap_or("#4c2b2c");
            // Sweep above the forehead, allowing for the flat front of box heads.
            if matches!(a.head, Ball) {
                // Tapered temples and locks above the ears.
                for sign in [-1., 1.] {
                    for k in 0..3 {
                        let f = k as f32;
                        s.add(
                            Ball,
                            head + face
                                * v(
                                    sign * (0.329 - f * 0.019),
                                    0.143 + 0.039 * f,
                                    0.071 + 0.044 * f,
                                ),
                            v(0.056, 0.165, 0.067),
                            face * Q::from_rotation_z(sign * (0.22 + 0.15 * f)),
                            hair,
                        );
                    }
                    for k in 0..3 {
                        let f = k as f32;
                        s.ball(
                            head + face
                                * v(
                                    sign * (0.157 + f * 0.024),
                                    -0.062 - 0.012 * (k % 2) as f32,
                                    0.307 - f * 0.013,
                                ),
                            0.008,
                            "#B56650",
                        );
                    }
                }
            }
            let front = if matches!(a.head, Ball) { 0.226 } else { 0.337 };
            for k in -2..=2 {
                let f = k as f32;
                let sweep = side(self.i);
                let y = 0.347 + 0.044 * (f * 1.4 * sweep).sin()
                    - if matches!(a.head, Ball) {
                        0.024 * f.abs()
                    } else {
                        0.
                    };
                s.add(
                    Ball,
                    head + face * v(f * 0.123, y, front - 0.013 * f.abs()),
                    v(0.177, 0.111, 0.089),
                    face * Q::from_rotation_z(-sweep * 0.47),
                    hair,
                );
                s.add(
                    Ball,
                    head + face * v(f * 0.116, 0.418 - 0.011 * f.abs(), 0.032),
                    v(0.151, 0.079, 0.281),
                    face * Q::from_rotation_y(sweep * 0.19),
                    hair,
                );
            }
            if !matches!(a.head, Ball) {
                s.add(
                    a.head,
                    head + face * v(0., 0.31, 0.),
                    v(0.379, 0.113, 0.349),
                    face,
                    hair,
                );
            }
            s.add(
                Ball,
                head + face * v(0., 0.123, -0.095),
                v(0.398, 0.36, 0.342),
                face,
                hair,
            );
            for j in 0..2 {
                let x = side(j);
                s.ball(head + face * v(x * 0.358, -0.005, 0.), 0.065, &a.skin);
                s.add(
                    Ball,
                    head + face * v(x * 0.384, -0.003, 0.047),
                    v(0.024, 0.034, 0.012),
                    face,
                    "#de836f",
                );
                for k in 0..3 {
                    let a = k as f32;
                    s.add(
                        Ball,
                        head + face
                            * v(x * (0.114 + a * 0.069), 0.322 - a * 0.021, 0.22 - a * 0.017),
                        v(0.143, 0.086, 0.115),
                        face * Q::from_rotation_z(-x * (0.28 + a * 0.18)),
                        hair,
                    );
                }
                s.add(
                    Ball,
                    head + face * v(x * 0.177, 0.278, 0.184),
                    v(0.224, 0.106, 0.145),
                    face * Q::from_rotation_z(-x * 0.42),
                    hair,
                );
            }
        }
        a.attach_scaled(
            &mut s.0,
            head,
            face,
            self.root,
            (hr / 0.47, if r.four() { 0.83 } else { 0.94 }),
        );
        let flat = !matches!(a.head, Ball | Cylinder);
        let blink =
            1. - 0.92 * (1. - ((self.u - 0.3 - 0.29 * self.i as f32) / 0.047).abs()).max(0.);
        for j in 0..2 {
            let x = side(j);
            let eye = head
                + face
                    * v(
                        x * hr * 0.427 + expr.gaze,
                        0.027,
                        hr * if flat { 0.942 } else { 0.862 },
                    );
            let eye_rot = face * Q::from_rotation_y(if flat { 0. } else { x * 0.38 });
            s.add(Ball, eye, v(0.058, 0.072 * blink, 0.031), eye_rot, LIGHT);
            s.add(
                Ball,
                eye + eye_rot * v(expr.gaze, 0., 0.022),
                v(0.041, 0.058 * blink, 0.024),
                eye_rot,
                "#47324b",
            );
            s.add(
                Ball,
                eye + eye_rot * v(expr.gaze, 0.004 * blink, 0.037),
                v(0.032, 0.046 * blink, 0.015),
                eye_rot,
                INK,
            );
            let brow_y = 0.114 + expr.lift;
            let brow_z = if flat {
                hr * 0.944
            } else {
                hr * 0.94 * (0.83 - (brow_y / (hr * 1.045)).powi(2)).max(0.1).sqrt()
            };
            s.add(
                Ball,
                head + face * v(x * hr * 0.41, brow_y, brow_z),
                v(0.061, 0.013, 0.019),
                face * Q::from_rotation_y(if flat { 0. } else { x * 0.48 })
                    * Q::from_rotation_z(-x * 0.14 + expr.tilt),
                INK,
            );
            if blink > 0.56 {
                s.ball(
                    eye + eye_rot * v(expr.gaze - 0.011, 0.017, 0.052),
                    0.012,
                    LIGHT,
                )
            }
            s.add(
                Ball,
                head + face * v(x * hr * 0.571, -0.057, hr * if flat { 0.942 } else { 0.77 }),
                v(0.045, 0.023, 0.016),
                face,
                "#fb997f",
            );
        }
        if r.hands() {
            s.ball(head + face * v(0., -0.035, hr * 0.94), 0.029, &a.skin);
            expr.mouth(
                s,
                head + face * v(0., -0.111, hr * if flat { 0.95 } else { 0.905 }),
                face,
                1.,
            );
        } else {
            s.add(
                Ball,
                head + face * v(0., -0.067, 0.317),
                v(if bird { 0.086 } else { 0.143 }, 0.082, 0.151),
                face,
                if bird { GOLD } else { LIGHT },
            );
            expr.mouth(
                s,
                head + face * v(0., -0.119, 0.445),
                face,
                if bird { 0.72 } else { 0.93 },
            );
            if !bird {
                s.ball(head + self.snout(), 0.053, INK)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::Script;
    use serde_json::{Value, json};

    fn stage(left: &str, right: &str) -> Value {
        let mut data: Value =
            serde_json::from_str(include_str!("../../examples/studio.json")).unwrap();
        data["design"]["left"]["anatomy"]["kind"] = json!(left);
        data["design"]["right"]["anatomy"]["kind"] = json!(right);
        data["beats"] = json!([
            "Paz caminó con la pelota.",
            "Paz entregó la pelota a Leo.",
            "Leo voló.",
            "Leo devolvió la pelota a Paz."
        ]);
        data
    }
    fn parse(data: &Value) -> Result<Script, String> {
        Script::parse(&serde_json::to_vec(data).unwrap())
    }

    #[test]
    fn diagonal_support_and_adaptive_height() {
        let s = parse(&stage("quadruped", "human")).unwrap();
        let r = s.design.as_ref().unwrap().actors[0].anatomy.unwrap();
        let pose = |t| Pose::new(r, s.beats[0], 0, t);
        for step in 0..4 {
            let p = pose((step as f32 + 0.5) / 4.);
            for pair in 0..2 {
                let j = (pair + step) % 2;
                let planted = p.foot(pair, 1 - j);
                assert!((planted.y - FLOOR - 0.071).abs() < 1e-5);
                assert!(planted.distance(pose(step as f32 / 4.).foot(pair, 1 - j)) < 1e-5);
                assert!(p.foot(pair, j).y > planted.y + 0.1);
            }
        }
        let tall = Pose::new(Anatomy { legs: 120, ..r }, s.beats[0], 0, 0.);
        assert!(tall.root.y > pose(0.).root.y);
        assert_eq!(tall.foot(0, 0), pose(0.).foot(0, 0));
    }
    #[test]
    fn model_examples_keep_one_prop_and_the_scripted_wing_tint() {
        let s = Script::parse(include_bytes!("../../examples/sky-designed.json")).unwrap();
        assert_eq!(
            s.design.as_ref().unwrap().actors[0].wing_color.as_deref(),
            Some("#24daca")
        );
        for data in [
            include_bytes!("../../examples/trail-designed.json").as_slice(),
            include_bytes!("../../examples/sky-designed.json").as_slice(),
        ] {
            let story = Script::parse(data).unwrap();
            for beat in 0..6 {
                let frame = story.pose((beat as f32 + 0.5) / 6.);
                assert_eq!(frame.iter().filter(|p| p.color == story.color).count(), 1);
            }
        }
    }

    #[test]
    fn scripted_flight_repairs_missing_wings_before_the_first_shot() {
        let mut data = stage("human", "dragon");
        data["shot"] = json!(0);
        let s = parse(&data).unwrap();
        assert!(s.design.unwrap().actors[1].anatomy.unwrap().can_fly());
        assert_eq!(s.beats[2].action, Action::Fly);
    }

    #[test]
    fn transfer_and_flight_are_seekable() {
        for (a, b) in [
            ("human", "quadruped"),
            ("dragon", "bird"),
            ("biped", "dragon"),
        ] {
            let mut data = stage(a, b);
            let winged = b != "quadruped";
            if winged {
                data["design"]["right"]["anatomy"]["wings"] = json!(90);
            }
            let mut s = parse(&data).unwrap();
            assert_eq!(
                s.beats[2].action,
                if winged { Action::Fly } else { Action::Listen }
            );
            let mut last = None;
            for i in 0..4 {
                s.shot = Some(i);
                let prop = |t| s.pose(t).last().unwrap().center;
                if let Some(end) = last {
                    assert!(prop(0.).distance(end) < 1e-5);
                }
                last = Some(prop(1.));
                if i == 2 && winged {
                    assert!(prop(0.5).y > prop(0.).y + 0.65);
                }
                for frame in 0..=40 {
                    let t = frame as f32 / 40.;
                    let solids = s.pose(t);
                    assert!(
                        solids
                            .iter()
                            .all(|p| p.center.is_finite() && p.rot.is_finite())
                    );
                    let center = solids.last().unwrap().center;
                    let mut contacts = 0;
                    for (j, actor) in s.design.as_ref().unwrap().actors.iter().enumerate() {
                        let pose = Pose::new(actor.anatomy.unwrap(), s.beats[i], j, t);
                        if pose.reach() >= 0.99999 {
                            if pose.rig.hands() {
                                assert!(solids.iter().any(|p| p.size == V::splat(0.098)
                                    && (p.center.distance(center) - 0.272).abs() < 0.001));
                            } else {
                                assert!(
                                    ((pose.head_at(Some(center)) + pose.snout()).distance(center)
                                        - 0.13)
                                        .abs()
                                        < 0.001
                                );
                            }
                            contacts += 1;
                        }
                    }
                    assert!(contacts >= 1);
                }
            }
        }
    }
    #[test]
    fn reject_bad_rigs_and_keep_legacy_files() {
        for (key, value) in [
            ("legs", json!(79)),
            ("torso", json!(121)),
            ("wings", json!(101)),
            ("tail", json!(-1)),
            ("kind", json!("unknown")),
        ] {
            let mut data = stage("human", "bird");
            data["design"]["left"]["anatomy"][key] = value;
            assert!(parse(&data).is_err());
        }
        assert!(Script::parse(include_bytes!("../../examples/island-designed.json")).is_ok());
    }
}
