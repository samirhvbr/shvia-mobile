//! The device token and the permission reply can arrive in either order.
//! Keep both in this process only. Server registration belongs to the authenticated page.

use super::SERVER_HOSTS;

#[derive(Default)]
pub(crate) enum Permission {
    #[default]
    Idle,
    Pending(Option<String>),
    Granted(Option<String>),
    Denied,
    Error,
}

impl Permission {
    /// Only the first eligible page may start a permission request in this process.
    pub(crate) fn begin(&mut self) -> bool {
        if !matches!(self, Self::Idle) {
            return false;
        }
        *self = Self::Pending(None);
        true
    }

    pub(crate) fn complete(&mut self, granted: Option<bool>) {
        if let Self::Pending(token) = self {
            *self = match granted {
                Some(true) => Self::Granted(token.take()),
                Some(false) => Self::Denied,
                None => Self::Error,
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
            Self::Error => ("error", ""),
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
    fn one_prompt_even_if_two_eligible_pages_finish_loading() {
        let mut permission = Permission::default();
        assert!(permission.begin());
        assert!(!permission.begin());
        permission.receive("ab01");
        assert!(!permission.script().contains("ab01"));
        permission.complete(Some(false));
        assert!(!permission.begin());
        permission.receive("ab02");
        assert!(permission.script().contains(")('denied','',"));
    }

    #[test]
    fn token_can_arrive_before_or_after_grant_and_rotate() {
        for early in [true, false] {
            let mut permission = Permission::default();
            assert!(permission.begin());
            if early {
                permission.receive("aB012f");
            }
            permission.complete(Some(true));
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
        permission.begin();
        permission.complete(None);
        assert!(permission.script().contains(")('error','',"));
        for invalid in ["", "xyz", "aa';alert(1);//"] {
            let mut permission = Permission::Granted(None);
            permission.receive(invalid);
            assert!(permission.script().contains(")('error','',"));
        }
    }
}
