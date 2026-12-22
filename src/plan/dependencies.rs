use super::Task;
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
pub(crate) enum DependencyError<'a> {
    Unknown { task: &'a str, dependency: &'a str },
    Cycle { task: &'a str, dependency: &'a str },
}

pub(crate) fn check(tasks: &[Task]) -> Result<(), DependencyError<'_>> {
    let by_id: HashMap<_, _> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for task in tasks {
        if let Some(dependency) = task
            .depends_on
            .iter()
            .find(|id| !by_id.contains_key(id.as_str()))
        {
            return Err(DependencyError::Unknown {
                task: &task.id,
                dependency,
            });
        }
    }
    let mut done = HashSet::new();
    while done.len() < by_id.len() {
        let previous = done.len();
        for task in tasks {
            if task.depends_on.iter().all(|id| done.contains(id.as_str())) {
                done.insert(task.id.as_str());
            }
        }
        if done.len() == previous {
            // Every unfinished node has an unfinished predecessor. Follow those edges until one repeats.
            let mut task = tasks
                .iter()
                .find(|t| !done.contains(t.id.as_str()))
                .unwrap();
            let mut seen = HashSet::new();
            loop {
                seen.insert(task.id.as_str());
                let dependency = task
                    .depends_on
                    .iter()
                    .find(|id| !done.contains(id.as_str()))
                    .unwrap();
                if seen.contains(dependency.as_str()) {
                    return Err(DependencyError::Cycle {
                        task: &task.id,
                        dependency,
                    });
                }
                task = by_id[dependency.as_str()];
            }
        }
    }
    Ok(())
}
