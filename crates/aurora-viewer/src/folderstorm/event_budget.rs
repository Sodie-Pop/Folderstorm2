//! How long a frame of a slow background loop may spend on the network's
//! messages (folderstorm/reviews/memory-crash-unsafe.md, finding 7).
//!
//! Aurora gives them 8 ms a frame, which at its 15 fps background cap is
//! 120 ms a second, and its gaming mode keeps that share at 2 fps
//! (`app/gaming_mode.rs`, `EVENT_BUDGET`). A character behind another
//! window runs at 5 fps by default and at 2 fps at the least
//! (`folderstorm_session::behind`), and the background cap goes down to
//! 1 fps: 8 ms a frame is then a third of that share or much less, and in a
//! busy region the messages pile up in memory faster than they are applied.

use std::time::Duration;

/// The time a second that the messages need, by Aurora's own measure.
const A_SECOND: Duration = Duration::from_millis(120);

/// The longest a frame may spend on them: that share at the slowest loop.
const LONGEST: Duration = A_SECOND;

/// `usual` for a frame, longer when the loop is held to `fps` frames a
/// second (0: not held) and draws too few of them for it. In front, frames
/// stay short: `usual`.
pub fn slow_loop(usual: Duration, fps: f32, in_front: bool) -> Duration {
    if in_front || !fps.is_finite() || fps <= 0.0 {
        return usual;
    }
    let share = A_SECOND.div_f32(fps.max(1.0));
    usual.max(share.min(LONGEST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_background_loop_applies_as_many_messages_a_second() {
        let usual = Duration::from_millis(8);
        for fps in [1.0, 2.0, 5.0, 10.0, 15.0, 30.0] {
            let a_second = slow_loop(usual, fps, false).as_secs_f32() * fps;
            assert!(a_second >= 0.1199, "{fps} fps: {a_second} s a second");
        }
        // enough frames, no cap, or in front: as usual
        for fps in [0.0, 15.0, 60.0, f32::NAN] {
            assert_eq!(slow_loop(usual, fps, false), usual, "{fps} fps");
        }
        assert_eq!(slow_loop(usual, 2.0, true), usual);
        // gaming mode's own longer budget stays
        let gaming = Duration::from_millis(60);
        assert_eq!(slow_loop(gaming, 5.0, false), gaming);
        assert_eq!(slow_loop(usual, 0.01, false), LONGEST);
    }
}
