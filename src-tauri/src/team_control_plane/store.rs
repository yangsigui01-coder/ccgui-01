use std::path::{Path, PathBuf};

use crate::storage::{backup_corrupted_file, with_storage_lock, write_string_atomically};

use super::types::{TeamControlPlaneDocument, TeamMemberRole, TEAM_CONTROL_PLANE_VERSION};

const STORE_FILE_NAME: &str = "team-control-plane.json";

#[derive(Debug, Clone)]
pub(crate) struct TeamControlPlaneStore {
    path: PathBuf,
}

impl TeamControlPlaneStore {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(STORE_FILE_NAME),
        }
    }

    #[cfg(test)]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn read_or_recover(
        &self,
        now: impl FnOnce() -> String,
    ) -> Result<TeamControlPlaneDocument, String> {
        match self.read_unlocked() {
            Ok(Some(document)) => Ok(document),
            Ok(None) => Ok(TeamControlPlaneDocument::empty(now())),
            Err(error) => {
                let backup_path = backup_corrupted_file(&self.path, &error);
                if backup_path.is_none() && self.path.exists() {
                    return Err(format!(
                        "Team Control Plane data is unreadable and could not be backed up: {error}"
                    ));
                }
                Ok(TeamControlPlaneDocument::empty(now()))
            }
        }
    }

    pub(crate) fn mutate<T>(
        &self,
        now: impl FnOnce() -> String,
        mutate: impl FnOnce(&mut TeamControlPlaneDocument) -> Result<T, String>,
    ) -> Result<(T, TeamControlPlaneDocument), String> {
        with_storage_lock(&self.path, || {
            let mut document = match self.read_unlocked() {
                Ok(Some(document)) => document,
                Ok(None) => TeamControlPlaneDocument::empty(now()),
                Err(error) => {
                    let backup_path = backup_corrupted_file(&self.path, &error);
                    return Err(match backup_path {
                        Some(path) => format!(
                            "Team Control Plane data was corrupt and was backed up to {}. Retry the operation to create a clean profile.",
                            path.display()
                        ),
                        None => format!(
                            "Team Control Plane data is corrupt and could not be backed up: {error}"
                        ),
                    });
                }
            };
            let result = mutate(&mut document)?;
            let serialized = serde_json::to_string_pretty(&document)
                .map_err(|error| format!("Failed to serialize Team Control Plane: {error}"))?;
            write_string_atomically(&self.path, &serialized)?;
            Ok((result, document))
        })
    }

    fn read_unlocked(&self) -> Result<Option<TeamControlPlaneDocument>, String> {
        if !self.path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(&self.path)
            .map_err(|error| format!("Failed to read {}: {error}", self.path.display()))?;
        let mut document: TeamControlPlaneDocument = serde_json::from_str(&raw)
            .map_err(|error| format!("Failed to parse {}: {error}", self.path.display()))?;
        if document.version == 1 {
            migrate_v1(&mut document);
        }
        if document.version != TEAM_CONTROL_PLANE_VERSION {
            return Err(format!(
                "Unsupported Team Control Plane schema version {}; expected {}",
                document.version, TEAM_CONTROL_PLANE_VERSION
            ));
        }
        Ok(Some(document))
    }
}

fn migrate_v1(document: &mut TeamControlPlaneDocument) {
    document.version = TEAM_CONTROL_PLANE_VERSION;
    document.runs.clear();
    for team in &mut document.teams {
        team.workspace_id = None;
        team.leader_member_id = None;
        for member in &mut team.members {
            member.member_role = TeamMemberRole::Worker;
            if member.job_description.is_none() {
                member.job_description = Some(member.role.clone());
            }
            member.can_execute = true;
        }
        for task in &mut team.tasks {
            task.run_id = None;
        }
    }
}
