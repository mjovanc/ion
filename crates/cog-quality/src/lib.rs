use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub claim_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityReviewRequest {
    pub draft: String,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityFinding {
    pub finding_id: String,
    pub severity: FindingSeverity,
    pub claim_id: Option<String>,
    pub category: FindingCategory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    UnsupportedClaim,
    Contradiction,
    CitationMismatch,
    MissingLimitation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimVerification {
    pub claim_id: String,
    pub status: VerificationStatus,
    pub evidence_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Supported,
    Contradicted,
    MissingEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QualityError {
    #[error("the quality input is invalid")]
    InvalidInput,
    #[error("the quality gate is unavailable")]
    Unavailable,
}

pub trait QualityGate: Send + Sync {
    fn review(&self, request: QualityReviewRequest) -> Result<Vec<QualityFinding>, QualityError>;
}

pub trait ClaimVerifier: Send + Sync {
    fn verify(
        &self,
        claim: Claim,
        evidence_ids: Vec<String>,
    ) -> Result<ClaimVerification, QualityError>;
}
