//! The commands about whose files a place holds (issue #1863): `headla files take-over` makes the folder or the bucket of the files this
//! project's, and `headla project new-id` makes a copy of a database a project of its own. Neither starts Headla: the start would stop at the
//! very marker they are for. Both write an entry in the activity list.

use crate::output::{say, warn};
use crate::{connect, plan, Config, StartError};
use headla_core::ApiResult;
use headla_db::Repositories;
use headla_services::files::owner::{new_id, Found, Owner};
use std::future::Future;

/// Connect as a start does, with the setup lock held while `work` runs; then the exit code of the command, whose words are printed.
async fn command<F>(cfg: &Config, work: impl FnOnce(Owner, Repositories) -> F) -> i32
where
    F: Future<Output = ApiResult<String>>,
{
    match on_project(cfg, work).await {
        Ok(done) => {
            say(done);
            0
        }
        Err(why) => {
            warn(why);
            1
        }
    }
}

async fn on_project<F>(
    cfg: &Config,
    work: impl FnOnce(Owner, Repositories) -> F,
) -> Result<String, StartError>
where
    F: Future<Output = ApiResult<String>>,
{
    let plan = plan(cfg)?;
    plan.warnings
        .iter()
        .for_each(|w| warn(format_args!("warning: {w}")));
    let (db, _, guard) = connect(&plan).await?;
    let repos = Repositories::postgres(&db);
    let owner = Owner::new(plan.files.storage, repos.settings.clone());
    let done = work(owner, repos).await;
    guard.release().await;
    db.pool.close().await;
    done.map_err(|e| StartError::Files(format!("nothing was finished: {e}")))
}

/// `headla files take-over`: the exit code.
pub async fn take_over(cfg: &Config) -> i32 {
    command(cfg, |owner, _| async move {
        let of = match owner.take_over().await? {
            Found::Own => return Ok("The files in this place are this project's already.".into()),
            Found::Nobody => "They had no marker of a project.".to_string(),
            Found::Other(id) => format!("They were those of the project {id}."),
        };
        Ok(format!(
            "The files in this place are this project's now. {of} Every night Headla removes the files there that this project does not know."
        ))
    })
    .await
}

/// `headla project new-id`: the exit code.
pub async fn renew_id(cfg: &Config) -> i32 {
    command(cfg, |_, repos| async move {
        let (before, after) = new_id(repos.settings.as_ref()).await?;
        Ok(format!(
            "This project has the id {after} now (before: {before}). It needs a folder or a bucket of its own for its files. When that holds a \
             copy of the files, run `headla files take-over` once."
        ))
    })
    .await
}
