use ion_protocol::{
    AppResult, ApplicationError, CURRENT_PROTOCOL_VERSION, QualityPolicy, RunEvent, RunId, RunPlan,
    RunStatus, RunSummary, ScaffoldResponse, UserRequest,
};
use ion_security::PolicyGuard;

pub use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Default)]
pub struct AppService {
    policy_guard: PolicyGuard,
}

#[derive(Debug, Clone)]
pub struct PreparedRun {
    request: UserRequest,
    policy: QualityPolicy,
    plan: RunPlan,
}

impl PreparedRun {
    pub fn request(&self) -> &UserRequest {
        &self.request
    }

    pub fn policy(&self) -> &QualityPolicy {
        &self.policy
    }

    pub fn plan(&self) -> &RunPlan {
        &self.plan
    }

    pub fn run_id(&self) -> &RunId {
        self.plan.run_id()
    }
}

impl AppService {
    pub fn prepare_scaffold_run(
        &self,
        request: UserRequest,
        policy: QualityPolicy,
    ) -> AppResult<PreparedRun> {
        validate_request(&request)?;
        let plan = RunPlan::scaffold(RunId::new(), &policy);

        Ok(PreparedRun {
            request,
            policy,
            plan,
        })
    }

    pub async fn execute_scaffold<F>(
        &self,
        prepared: &PreparedRun,
        cancellation: CancellationToken,
        mut emit: F,
    ) -> AppResult<RunSummary>
    where
        F: FnMut(RunEvent) -> AppResult<()> + Send,
    {
        let run_id = prepared.run_id().clone();
        emit(RunEvent::RunStarted {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id: run_id.clone(),
            privacy_boundary: prepared.policy().privacy_boundary,
            quality_effort: prepared.policy().effort,
        })?;
        if cancellation.is_cancelled() {
            return emit_cancelled(&mut emit, run_id, 0);
        }

        tokio::task::yield_now().await;
        emit(RunEvent::PlanCreated {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id: run_id.clone(),
            plan: prepared.plan().clone(),
        })?;
        if cancellation.is_cancelled() {
            return emit_cancelled(&mut emit, run_id, 0);
        }

        tokio::task::yield_now().await;
        let policy_summary = self.policy_guard.scaffold_policy_summary(prepared.policy());
        emit(RunEvent::PolicyChecked {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id: run_id.clone(),
            summary: policy_summary,
        })?;
        if cancellation.is_cancelled() {
            return emit_cancelled(&mut emit, run_id, 1);
        }

        tokio::task::yield_now().await;
        let response = ScaffoldResponse::deterministic();
        emit(RunEvent::ScaffoldResponseProduced {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id: run_id.clone(),
            response: response.clone(),
        })?;
        if cancellation.is_cancelled() {
            return emit_cancelled(&mut emit, run_id, 2);
        }

        let summary = RunSummary {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id,
            status: RunStatus::Completed,
            completed_steps: 2,
            response: Some(response),
        };
        emit(RunEvent::RunCompleted {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            summary: summary.clone(),
        })?;

        Ok(summary)
    }
}

fn validate_request(request: &UserRequest) -> AppResult<()> {
    if request.protocol_version != CURRENT_PROTOCOL_VERSION {
        return Err(ApplicationError::UnsupportedProtocol {
            received: request.protocol_version,
        });
    }
    if request.prompt.trim().is_empty() {
        return Err(ApplicationError::InvalidRequest {
            message: "Enter a request before starting a scaffold run.".to_owned(),
        });
    }
    if request.prompt.chars().count() > 16_000 {
        return Err(ApplicationError::InvalidRequest {
            message: "The scaffold run request exceeds the 16,000-character limit.".to_owned(),
        });
    }

    Ok(())
}

fn emit_cancelled<F>(emit: &mut F, run_id: RunId, completed_steps: u8) -> AppResult<RunSummary>
where
    F: FnMut(RunEvent) -> AppResult<()>,
{
    let summary = RunSummary {
        protocol_version: CURRENT_PROTOCOL_VERSION,
        run_id,
        status: RunStatus::Cancelled,
        completed_steps,
        response: None,
    };
    emit(RunEvent::RunCancelled {
        protocol_version: CURRENT_PROTOCOL_VERSION,
        summary: summary.clone(),
    })?;
    Ok(summary)
}
