use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub display_name: String,
    pub public_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreConfig {
    pub server_url: Option<String>,
    pub device_group_id: Option<String>,
    pub identity: DeviceIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPhase {
    Stopped,
    Disconnected,
    Connecting,
    Ready,
    Backoff,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncSnapshot {
    pub phase: SyncPhase,
    pub pending_outbox: u64,
    pub last_acked_server_sequence: Option<u64>,
}

impl Default for SyncSnapshot {
    fn default() -> Self {
        Self {
            phase: SyncPhase::Stopped,
            pending_outbox: 0,
            last_acked_server_sequence: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    EmptyDeviceId,
    EmptyDeviceGroupId,
}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => formatter.write_str("device_id must not be empty"),
            Self::EmptyDeviceGroupId => formatter.write_str("device_group_id must not be empty"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Debug)]
pub struct Core {
    config: CoreConfig,
    snapshot: SyncSnapshot,
}

impl Core {
    pub fn new(config: CoreConfig) -> Result<Self, CoreError> {
        if config.identity.device_id.trim().is_empty() {
            return Err(CoreError::EmptyDeviceId);
        }
        if config
            .device_group_id
            .as_deref()
            .is_some_and(|group| group.trim().is_empty())
        {
            return Err(CoreError::EmptyDeviceGroupId);
        }

        Ok(Self {
            config,
            snapshot: SyncSnapshot::default(),
        })
    }

    pub fn config(&self) -> &CoreConfig {
        &self.config
    }

    pub fn snapshot(&self) -> &SyncSnapshot {
        &self.snapshot
    }

    pub fn stop(&mut self) {
        self.snapshot.phase = SyncPhase::Stopped;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> DeviceIdentity {
        DeviceIdentity {
            device_id: "dev_test".to_owned(),
            display_name: "Test Device".to_owned(),
            public_key: "not-a-real-key".to_owned(),
        }
    }

    #[test]
    fn core_starts_stopped() {
        let core = Core::new(CoreConfig {
            server_url: None,
            device_group_id: None,
            identity: identity(),
        })
        .expect("valid configuration");

        assert_eq!(core.snapshot().phase, SyncPhase::Stopped);
        assert_eq!(core.snapshot().pending_outbox, 0);
    }

    #[test]
    fn blank_device_id_is_rejected() {
        let result = Core::new(CoreConfig {
            server_url: None,
            device_group_id: None,
            identity: DeviceIdentity {
                device_id: "  ".to_owned(),
                ..identity()
            },
        });

        assert!(matches!(result, Err(CoreError::EmptyDeviceId)));
    }
}
