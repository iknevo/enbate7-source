//! The support and write contract shared by settings descriptions and writes.

use super::{ControlError, Key, managed, registry::needs};
use crate::policy::Policy;

pub(super) struct Environment<'a> {
    pub policy: Policy,
    pub capability: &'a dyn Fn(&str) -> bool,
}

impl Environment<'static> {
    pub fn current() -> Self {
        Self {
            policy: Policy::current(),
            capability: &crate::rune_ui::capability,
        }
    }
}

pub(super) struct SettingAccess {
    pub supported: bool,
    pub writable: bool,
    pub refusal: Option<ControlError>,
}

pub(super) fn setting_access(key: &Key, env: &Environment<'_>) -> SettingAccess {
    let unsupported = unsupported(key, env);
    let supported = unsupported.is_none();
    let refusal = key.read_only.map(|why| {
        ControlError::new(
            "read-only",
            format!("`{}` can't be set here: {why}", key.key),
        )
    });
    let refusal = refusal
        .or_else(|| {
            env.policy
                .setting_lock(key.key)
                .map(|lock| managed(key.key, lock))
        })
        .or(unsupported);
    SettingAccess {
        supported,
        writable: refusal.is_none(),
        refusal,
    }
}

pub(super) fn check_write(key: &Key, env: &Environment<'_>) -> Result<(), ControlError> {
    match setting_access(key, env).refusal {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn unsupported(key: &Key, env: &Environment<'_>) -> Option<ControlError> {
    let name = key.key;
    let capability = needs(name).filter(|name| !(env.capability)(name))?;
    let why =
        format!("does nothing on this OS: it needs {capability}, which Enbate7 has only elsewhere");
    Some(ControlError::new("unsupported", format!("`{name}` {why}")))
}

#[cfg(test)]
mod tests {
    use super::super::{AppSettings, describe, keys};
    use super::*;
    use crate::policy::Lock;

    fn capability(macos: bool, name: &str) -> bool {
        match name {
            "dock_icon" | "screen_vocabulary" | "learn_from_corrections" => macos,
            "listener_control" => !macos,
            _ => panic!("add a capability fixture for {name}"),
        }
    }

    #[test]
    fn every_key_describes_the_same_support_and_write_contract_in_every_environment() {
        let json = serde_json::to_value(AppSettings::default()).unwrap();
        for macos in [true, false] {
            for policy in [Policy::default(), Policy::default().with(Lock::Annotate)] {
                let capabilities = |name: &str| capability(macos, name);
                let env = Environment {
                    policy,
                    capability: &capabilities,
                };
                for key in keys() {
                    let described = describe(key, &json, &env);
                    let write = check_write(key, &env);
                    assert_eq!(
                        described.writable,
                        write.is_ok(),
                        "{}: macos={macos}",
                        key.key
                    );
                    let unlocked = Environment {
                        policy: Policy::default(),
                        ..env
                    };
                    assert_eq!(
                        described.available,
                        describe(key, &json, &unlocked).available,
                        "locks cannot change support: {}",
                        key.key
                    );
                    if !described.available {
                        assert!(!described.writable, "{}", key.key);
                    }
                    if key.read_only.is_some() {
                        assert_eq!(write.unwrap_err().code, "read-only");
                    }
                }
                let key = keys().find(|key| key.key == "show_dock_icon").unwrap();
                assert_eq!(describe(key, &json, &env).available, macos);
                let key = keys().find(|key| key.key == "capture.enabled").unwrap();
                let access = setting_access(key, &env);
                assert!(access.supported);
                assert_eq!(access.writable, policy.setting_lock(key.key).is_none());
            }
        }
    }
}
