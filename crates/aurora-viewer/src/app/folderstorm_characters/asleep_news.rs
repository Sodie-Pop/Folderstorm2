//! Folderstorm: what a hibernating viewer still does with what the session
//! brings (`sleep.rs`).
//!
//! `App::frame` returns where the renderer is taken, and these steps come
//! after it: without them a character that hibernates played no alert, told
//! the system nothing, and waited for ever for a teleport or crossing the
//! region never confirmed; its messages were all told at once when it woke.
//!
//! Each message is handled once: it leaves the world's lists here, as in
//! `App::update_sounds`, which finds nothing left to tell at the wake. The
//! viewer's own sounds are cut while it hibernates (`sleep::Facts::heard`),
//! so they are dropped, not kept for the wake.

use super::*;

impl App {
    /// Every tick while hibernating, after the frame's first half.
    pub(super) fn folderstorm_asleep_news(&mut self, now: Instant) {
        if !self.folderstorm_asleep() || !self.in_world() {
            return;
        }
        self.folderstorm_asleep_arrival(now);
        // first, as in `update_sounds`: it reads the lists emptied below
        self.folderstorm_background_alerts();
        let in_sight = crate::ui::chat::conversations_in_sight(&self.egui_ctx, &self.chat_ui, self.panels.chat);
        let flashes = tell_messages(&mut self.world, &in_sight);
        let minimized = crate::ui::widgets::floater_minimized(&self.egui_ctx, "conversations");
        if flashes && self.settings.flash_conversations_button && (!self.panels.chat || minimized) {
            let time = self.egui_ctx.input(|i| i.time);
            self.chat_ui.button_flash.message(time, !self.panels.chat);
        }
        self.update_attention();
        self.folderstorm_alerts_tick();
    }

    /// No answer from the region: stop waiting, as the frame's second half
    /// does awake (`World::arrival_overdue`), without its teleport screen.
    fn folderstorm_asleep_arrival(&mut self, now: Instant) {
        if !self.world.arrival_overdue(now, self.world.own_attachment_count()) {
            return;
        }
        let kind = if self.world.teleporting {
            aurora_net::transition::Kind::Teleport
        } else {
            aurora_net::transition::Kind::Crossing
        };
        aurora_net::transition::end(
            Some(kind),
            "failed (the region did not confirm the arrival in time, hibernating)",
            &self.net.stats,
        );
        self.demo_tp_start = None;
        self.world.give_up_arrival();
        self.net.send(NetCommand::ArrivalGivenUp);
    }
}

/// The conversations' messages told (toast, bell, taskbar, system), and
/// the sounds nobody hears dropped. True when one flashes the Conversations
/// button.
fn tell_messages(world: &mut World, in_sight: &[Option<uuid::Uuid>]) -> bool {
    let mut flashes = false;
    for message in std::mem::take(&mut world.im_messages) {
        flashes |= world.message_flashes_conversations(&message);
        world.notify_message(&message, in_sight.contains(&Some(message.session)));
        world.message_attention(&message);
    }
    world.ui_sounds.clear();
    world.balance_changes.clear();
    world.health_changes.clear();
    world.typing_started.clear();
    flashes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::attention::Cause;

    const JANE: uuid::Uuid = uuid::Uuid::from_u128(2);

    fn world() -> World {
        let mut world = World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        world.agent_id = uuid::Uuid::from_u128(1);
        // the world is shown, past the login
        world.notifications.started = true;
        world.notifications.toasts = Default::default();
        world
    }

    fn message_arrives(world: &mut World, text: &str) {
        receive(world, 0, text);
    }

    fn receive(world: &mut World, dialog: u8, text: &str) {
        world.apply(NetEvent::InstantMessage(aurora_net::InstantMessage {
            from_agent_id: JANE,
            from_name: "Jane Doe".into(),
            to_agent_id: world.agent_id,
            dialog,
            session_id: uuid::Uuid::from_u128(3),
            message: text.into(),
            offline: false,
            from_group: false,
            binary_bucket: Vec::new(),
            timestamp: 0,
        }));
    }

    #[test]
    fn a_group_mention_survives_another_message_in_the_same_tick() {
        use crate::world::groups::dialog::SESSION_SEND;
        let mut world = world();
        let session = uuid::Uuid::from_u128(3);
        world.groups.sessions.entry(session).or_default().group = true;
        let mention = format!("hi secondlife:///app/agent/{}/mention", world.agent_id);
        receive(&mut world, SESSION_SEND, &mention);
        receive(&mut world, SESSION_SEND, "ordinary chat");
        assert!(tell_messages(&mut world, &[]));
        let mut messages = world
            .attention
            .iter()
            .filter(|a| matches!(a.cause, Cause::Mention | Cause::Message));
        let first = messages.next().unwrap();
        assert_eq!(first.cause, Cause::Mention);
        assert!(first.notice.as_ref().unwrap().body.contains(&mention));
        let second = messages.next().unwrap();
        assert_eq!(second.cause, Cause::Message);
        assert!(second.notice.is_none());
        assert!(messages.next().is_none());
    }

    #[test]
    fn a_message_is_told_once_and_nothing_is_left_for_the_wake() {
        let mut world = world();
        message_arrives(&mut world, "are you there?");
        world.ui_sounds.push(crate::ui_sound::UiSound::TeleportOut);
        world.balance_changes.push((Some(1), 2));
        world.health_changes.push((100.0, 80.0));
        world.typing_started.push(JANE);
        assert_eq!(world.im_messages.len(), 1);

        assert!(tell_messages(&mut world, &[]), "the button flashes");
        let told = |world: &World| world.attention.iter().filter(|a| a.cause == Cause::Message).count();
        assert_eq!(told(&world), 1);
        assert_eq!(world.notifications.list.len(), 1, "one toast");
        assert!(world.im_messages.is_empty() && world.ui_sounds.is_empty());
        assert!(world.balance_changes.is_empty() && world.health_changes.is_empty() && world.typing_started.is_empty());

        // the next ticks, and the first frame awake, have nothing to repeat
        assert!(!tell_messages(&mut world, &[]));
        assert_eq!((told(&world), world.notifications.list.len()), (1, 1));
    }

    #[test]
    fn a_conversation_in_sight_gets_no_toast() {
        let mut world = world();
        message_arrives(&mut world, "hello");
        tell_messages(&mut world, &[Some(JANE)]);
        assert!(world.notifications.list.is_empty());
        assert_eq!(world.attention.len(), 1, "the system is still asked: the settings decide");
    }
}
