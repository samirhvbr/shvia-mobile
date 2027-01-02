//! The device token and the permission reply can arrive in either order.
//! Keep both in this process only. Server registration belongs to the authenticated page.

use super::SERVER_HOSTS;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    Load,
    Focus,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Query {
    Request,
    Settings { register: bool },
}

#[derive(Default)]
pub(crate) enum Permission {
    #[default]
    Idle,
    Pending(Option<String>),
    Granted(Option<String>),
    Denied,
    Undetermined,
    Error,
    NoChannel,
}

impl Permission {
    /// Check the current page's opt-in without publishing a cached token or decision.
    pub(crate) fn probe(&self, trigger: Trigger) -> Option<String> {
        match self {
            Self::Idle | Self::Pending(_) if trigger == Trigger::Focus => None,
            Self::NoChannel => Some(self.script()),
            _ => Some(Self::Idle.script()),
        }
    }

    /// Only the first eligible page load can ask. A focus event never shows a prompt.
    pub(crate) fn begin(&mut self, trigger: Trigger) -> Option<Query> {
        let query = match self {
            Self::Idle if trigger == Trigger::Load => Query::Request,
            Self::Idle | Self::Pending(_) | Self::NoChannel => return None,
            _ => Query::Settings {
                register: !matches!(self, Self::Granted(Some(_))),
            },
        };
        let previous = match self {
            Self::Granted(token) => token.take(),
            _ => None,
        };
        *self = Self::Pending(previous);
        Some(query)
    }

    pub(crate) fn complete(&mut self, status: Option<&str>) {
        if let Self::Pending(token) = self {
            *self = match status {
                Some("granted") => Self::Granted(token.take()),
                Some("denied") => Self::Denied,
                Some("undetermined") => Self::Undetermined,
                _ => Self::Error,
            };
        }
    }

    /// Publish rotations too. Never interpolate an arbitrary plugin value into JavaScript.
    pub(crate) fn receive(&mut self, value: &str) {
        if let Self::Pending(token) | Self::Granted(token) = self {
            if value.is_empty() || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
                *self = Self::Error;
            } else {
                *token = Some(value.to_owned());
            }
        }
    }

    pub(crate) fn script(&self) -> String {
        let (status, token) = match self {
            Self::Idle | Self::Pending(_) => ("pending", ""),
            Self::Granted(token) => ("granted", token.as_deref().unwrap_or("")),
            Self::Denied => ("denied", ""),
            Self::Undetermined => ("off", ""),
            Self::Error | Self::NoChannel => ("error", ""),
        };
        format!(
            "({})('{status}','{token}',{SERVER_HOSTS:?});",
            include_str!("push_token.js")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returning_from_settings_rechecks_denial_grant_and_error_without_another_prompt() {
        let mut state = Permission::default();
        assert!(state.probe(Trigger::Focus).is_none());
        assert_eq!(state.begin(Trigger::Focus), None);
        assert_eq!(state.begin(Trigger::Load), Some(Query::Request));
        state.complete(Some("denied"));
        for trigger in [Trigger::Focus, Trigger::Load] {
            assert_eq!(
                state.begin(trigger),
                Some(Query::Settings { register: true })
            );
            assert_eq!(state.begin(Trigger::Focus), None);
            assert_eq!(state.begin(Trigger::Load), None);
            state.receive("aabb");
            assert!(!state.script().contains("aabb"));
            state.complete(Some("granted"));
            assert!(state.script().contains(")('granted','aabb',"));
            let probe = state.probe(trigger).unwrap();
            assert!(!probe.contains("aabb") && probe.contains(")('pending','',"));
            assert_eq!(
                state.begin(trigger),
                Some(Query::Settings { register: false })
            );
            state.complete(Some("granted"));
            assert!(state.script().contains(")('granted','aabb',"));
            assert_eq!(
                state.begin(trigger),
                Some(Query::Settings { register: false })
            );
            state.complete(Some("denied"));
            state.receive("ccdd");
            assert!(state.script().contains(")('denied','',"));
            assert_eq!(
                state.begin(trigger),
                Some(Query::Settings { register: true })
            );
            state.complete(None);
            assert!(state.script().contains(")('error','',"));
        }
    }

    #[test]
    fn a_failed_settings_check_discards_even_a_token_rotated_during_the_read() {
        let mut state = Permission::Granted(Some("aabb".into()));
        assert_eq!(
            state.begin(Trigger::Focus),
            Some(Query::Settings { register: false })
        );
        state.receive("ccdd");
        assert!(state.script().contains(")('pending','',"));
        state.complete(None);
        state.receive("eeff");
        assert!(state.script().contains(")('error','',"));
        assert_eq!(
            state.begin(Trigger::Focus),
            Some(Query::Settings { register: true })
        );
        state.complete(Some("granted"));
        assert!(state.script().contains(")('granted','',"));
        state.receive("abcd");
        assert!(state.script().contains(")('granted','abcd',"));
    }

    #[test]
    fn an_unknown_decision_or_a_missing_channel_never_publishes_a_token() {
        let mut state = Permission::default();
        state.begin(Trigger::Load);
        state.complete(None);
        assert_eq!(
            state.begin(Trigger::Focus),
            Some(Query::Settings { register: true })
        );
        state.complete(Some("undetermined"));
        assert!(state.script().contains(")('off','',"));
        assert_eq!(
            state.begin(Trigger::Load),
            Some(Query::Settings { register: true })
        );
        state.complete(Some("unknown"));
        assert!(state.script().contains(")('error','',"));
        let mut disconnected = Permission::NoChannel;
        assert_eq!(disconnected.begin(Trigger::Load), None);
        assert_eq!(disconnected.begin(Trigger::Focus), None);
        assert!(disconnected
            .probe(Trigger::Load)
            .unwrap()
            .contains(")('error','',"));
    }

    #[test]
    fn one_prompt_even_if_two_eligible_pages_finish_loading() {
        let mut permission = Permission::default();
        assert_eq!(permission.begin(Trigger::Load), Some(Query::Request));
        assert_eq!(permission.begin(Trigger::Load), None);
        permission.receive("ab01");
        assert!(!permission.script().contains("ab01"));
        permission.complete(Some("denied"));
        permission.receive("ab02");
        assert!(permission.script().contains(")('denied','',"));
        assert_eq!(
            permission.begin(Trigger::Load),
            Some(Query::Settings { register: true })
        );
    }

    #[test]
    fn token_can_arrive_before_or_after_grant_and_rotate() {
        for early in [true, false] {
            let mut permission = Permission::default();
            assert_eq!(permission.begin(Trigger::Load), Some(Query::Request));
            if early {
                permission.receive("aB012f");
            }
            permission.complete(Some("granted"));
            if !early {
                assert!(permission.script().contains(")('granted','',"));
                permission.receive("aB012f");
            }
            let js = permission.script();
            assert!(js.starts_with(&format!("({}", include_str!("push_token.js"))));
            assert!(js.ends_with(&format!(")('granted','aB012f',{SERVER_HOSTS:?});")));
            permission.receive("cD34");
            assert!(permission.script().contains(")('granted','cD34',"));
        }
    }

    #[test]
    fn permission_failure_and_invalid_tokens_are_unavailable() {
        let mut permission = Permission::default();
        permission.begin(Trigger::Load);
        permission.complete(None);
        assert!(permission.script().contains(")('error','',"));
        for invalid in ["", "xyz", "aa';alert(1);//"] {
            let mut permission = Permission::Granted(None);
            permission.receive(invalid);
            assert!(permission.script().contains(")('error','',"));
        }
    }
}
