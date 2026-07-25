use async_trait::async_trait;
use ion_protocol::{RunSummary, ScaffoldResponse};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingRecord {
    pub key: String,
    pub value_json: String,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub conversation_id: String,
    pub title: String,
    pub ephemeral: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRun {
    pub summary: RunSummary,
    pub response: Option<ScaffoldResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredEvidence {
    pub evidence_id: String,
    pub source_id: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretReference {
    pub secret_id: String,
    pub purpose: SecretPurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretPurpose {
    ProviderCredential,
    SearchCredential,
    ExtensionCredential,
}

pub struct SecretMaterial {
    _bytes: Vec<u8>,
}

impl SecretMaterial {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { _bytes: bytes }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoreArea {
    Settings,
    Conversations,
    Runs,
    Evidence,
    Secrets,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("the requested store area is unavailable")]
    Unavailable { area: StoreArea },
    #[error("the requested record was not found")]
    NotFound { area: StoreArea },
    #[error("the store operation could not be completed")]
    OperationFailed { area: StoreArea },
}

#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<SettingRecord>, StoreError>;

    async fn put(&self, record: SettingRecord) -> Result<(), StoreError>;
}

#[async_trait]
pub trait ConversationStore: Send + Sync {
    async fn get(&self, conversation_id: &str) -> Result<Option<ConversationRecord>, StoreError>;

    async fn put(&self, record: ConversationRecord) -> Result<(), StoreError>;
}

#[async_trait]
pub trait RunStore: Send + Sync {
    async fn get(&self, run_id: &str) -> Result<Option<StoredRun>, StoreError>;

    async fn put(&self, run: StoredRun) -> Result<(), StoreError>;
}

#[async_trait]
pub trait EvidenceStore: Send + Sync {
    async fn get(&self, evidence_id: &str) -> Result<Option<StoredEvidence>, StoreError>;

    async fn put(&self, evidence: StoredEvidence) -> Result<(), StoreError>;
}

#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn put(
        &self,
        reference: SecretReference,
        material: SecretMaterial,
    ) -> Result<(), StoreError>;

    async fn delete(&self, reference: SecretReference) -> Result<(), StoreError>;

    async fn exists(&self, reference: &SecretReference) -> Result<bool, StoreError>;
}
