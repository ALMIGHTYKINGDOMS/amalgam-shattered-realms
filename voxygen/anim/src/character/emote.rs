use super::{
    super::{Animation, vek::*},
    CharacterSkeleton, SkeletonAttr,
};
use common::player_comm::Emote;
use core::f32::consts::PI;

/// A short procedural animation for each emote on the emote wheel.
pub struct EmoteAnimation;

impl Animation for EmoteAnimation {
    type Dependency<'a> = (Emote, f32);
    type Skeleton = CharacterSkeleton;

    #[cfg(feature = "use-dyn-lib")]
    const UPDATE_FN: &'static [u8] = b"character_emote\0";

    #[cfg_attr(feature = "be-dyn-lib", unsafe(export_name = "character_emote"))]
    fn update_skeleton_inner(
        skeleton: &Self::Skeleton,
        (emote, progress): Self::Dependency<'_>,
        anim_time: f32,
        rate: &mut f32,
        s_a: &SkeletonAttr,
    ) -> Self::Skeleton {
        *rate = 1.0;
        let mut next = (*skeleton).clone();
        let t = anim_time;
        let envelope = (progress * PI).sin().max(0.0);
        let wave = (t * 8.0).sin();
        let bounce = (t * 6.0).sin();

        // Reset arm poses before applying the emote so each one is distinct.
        next.hand_l.position = Vec3::new(-s_a.hand.0, s_a.hand.1, s_a.hand.2);
        next.hand_r.position = Vec3::new(s_a.hand.0, s_a.hand.1, s_a.hand.2);

        match emote {
            Emote::Wave => {
                next.hand_r.position = Vec3::new(
                    s_a.hand.0 + 2.0,
                    s_a.hand.1 + 8.0 + envelope,
                    s_a.hand.2 + 2.0,
                );
                next.hand_r.orientation = Quaternion::rotation_y(0.4 * wave * envelope)
                    * Quaternion::rotation_x(-1.2);
                next.head.orientation = Quaternion::rotation_z(0.12 * envelope);
            },
            Emote::Bow => {
                let bend = envelope * 0.65;
                next.chest.orientation = Quaternion::rotation_x(bend);
                next.head.orientation = Quaternion::rotation_x(bend * 0.5);
                next.torso.position = Vec3::new(0.0, -2.2 - envelope * 1.2, 0.0);
                next.hand_l.position = Vec3::new(-s_a.hand.0 - 1.0, s_a.hand.1 + 1.0, s_a.hand.2);
            },
            Emote::Cheer => {
                let lift = 10.0 + envelope * 6.0 + bounce * 0.5;
                next.hand_l.position =
                    Vec3::new(-s_a.hand.0 - 1.0, s_a.hand.1 + lift, s_a.hand.2);
                next.hand_r.position = Vec3::new(s_a.hand.0 + 1.0, s_a.hand.1 + lift, s_a.hand.2);
                next.hand_l.orientation = Quaternion::rotation_x(-1.7);
                next.hand_r.orientation = Quaternion::rotation_x(-1.7);
                next.torso.position = Vec3::new(0.0, -2.2 - bounce.abs() * 1.4 * envelope, 0.0);
            },
            Emote::Laugh => {
                next.chest.orientation =
                    Quaternion::rotation_x(-0.25 * envelope + bounce * 0.06 * envelope);
                next.head.orientation = Quaternion::rotation_x(-0.2 * envelope);
                next.hand_l.position = Vec3::new(-s_a.hand.0, s_a.hand.1 + 1.5, s_a.hand.2 + 1.0);
                next.hand_r.position = Vec3::new(s_a.hand.0, s_a.hand.1 + 1.5, s_a.hand.2 + 1.0);
            },
            Emote::Shrug => {
                let out = 2.5 * envelope;
                next.hand_l.position =
                    Vec3::new(-s_a.hand.0 - out, s_a.hand.1 + 3.0 * envelope, s_a.hand.2);
                next.hand_r.position =
                    Vec3::new(s_a.hand.0 + out, s_a.hand.1 + 3.0 * envelope, s_a.hand.2);
                next.hand_l.orientation = Quaternion::rotation_z(0.8 * envelope);
                next.hand_r.orientation = Quaternion::rotation_z(-0.8 * envelope);
                next.head.orientation = Quaternion::rotation_z(0.2 * envelope);
                next.shoulder_l.orientation = Quaternion::rotation_z(0.25 * envelope);
                next.shoulder_r.orientation = Quaternion::rotation_z(-0.25 * envelope);
            },
            Emote::Salute => {
                next.hand_r.position = Vec3::new(
                    s_a.hand.0 - 1.5,
                    s_a.hand.1 + 8.5 * envelope,
                    s_a.hand.2 + 1.5,
                );
                next.hand_r.orientation = Quaternion::rotation_z(-0.9) * Quaternion::rotation_x(-1.4);
                next.chest.orientation = Quaternion::rotation_x(-0.12 * envelope);
            },
            Emote::Point => {
                next.hand_r.position = Vec3::new(
                    s_a.hand.0 - 1.0,
                    s_a.hand.1 + 1.0,
                    s_a.hand.2 + 4.0 * envelope,
                );
                next.hand_r.orientation = Quaternion::rotation_x(-PI / 2.0);
                next.head.orientation = Quaternion::rotation_z(-0.15 * envelope);
                next.chest.orientation = Quaternion::rotation_x(-0.08 * envelope);
            },
            Emote::Dance => {
                next.chest.orientation = Quaternion::rotation_z(bounce * 0.25 * envelope)
                    * Quaternion::rotation_x(bounce * 0.08);
                next.torso.orientation = Quaternion::rotation_z(bounce * -0.15 * envelope);
                next.hand_l.position = Vec3::new(
                    -s_a.hand.0 - 1.0,
                    s_a.hand.1 + 5.0 + bounce * 2.0,
                    s_a.hand.2 + 1.0,
                );
                next.hand_r.position = Vec3::new(
                    s_a.hand.0 + 1.0,
                    s_a.hand.1 + 5.0 - bounce * 2.0,
                    s_a.hand.2 + 1.0,
                );
                next.head.orientation = Quaternion::rotation_z(bounce * 0.15 * envelope);
            },
            Emote::Clap => {
                let clap = (t * 12.0).sin();
                let mid = 1.6 + clap * 0.5 * envelope;
                next.hand_l.position =
                    Vec3::new(-s_a.hand.0 + 6.0 + mid, s_a.hand.1 + 5.0, s_a.hand.2 + 2.0);
                next.hand_r.position =
                    Vec3::new(s_a.hand.0 - 6.0 - mid, s_a.hand.1 + 5.0, s_a.hand.2 + 2.0);
                next.hand_l.orientation = Quaternion::rotation_x(-1.2);
                next.hand_r.orientation = Quaternion::rotation_x(-1.2);
            },
            Emote::Flex => {
                let curl = 0.7 + 0.25 * envelope;
                next.hand_r.position =
                    Vec3::new(s_a.hand.0 + 3.0, s_a.hand.1 + 7.0 + envelope * 2.0, s_a.hand.2);
                next.hand_r.orientation = Quaternion::rotation_z(curl) * Quaternion::rotation_x(-1.4);
                next.hand_l.position = Vec3::new(-s_a.hand.0 - 2.0, s_a.hand.1 + 1.0, s_a.hand.2);
                next.chest.orientation = Quaternion::rotation_z(0.12 * envelope);
                next.head.orientation = Quaternion::rotation_z(-0.1 * envelope);
            },
            Emote::Beckon => {
                let pull = (t * 7.0).sin() * 0.5;
                next.hand_r.position = Vec3::new(
                    s_a.hand.0 + 1.0 + 3.0 * envelope * (0.5 + pull),
                    s_a.hand.1 + 6.0 + envelope,
                    s_a.hand.2 + 2.0,
                );
                next.hand_r.orientation = Quaternion::rotation_x(-1.5 - pull * 0.4);
                next.head.orientation = Quaternion::rotation_z(0.12 * envelope);
            },
            Emote::Facepalm => {
                next.hand_r.position =
                    Vec3::new(s_a.hand.0 - 2.0, s_a.hand.1 + 11.0 * envelope, s_a.hand.2 + 2.0);
                next.hand_r.orientation = Quaternion::rotation_x(-1.9) * Quaternion::rotation_z(-0.4);
                next.head.orientation = Quaternion::rotation_x(0.35 * envelope);
                next.chest.orientation = Quaternion::rotation_x(0.1 * envelope);
            },
        }

        next
    }
}
