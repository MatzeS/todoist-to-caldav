use std::collections::HashMap;

use anyhow::{Result, bail};

use serde::{Deserialize, Serialize};
use todoist_api::{Due, Project, Section, Task, TodoistWrapper};

pub mod recurrence;

/// A Task item from todoist.
/// Very similar to [todoist_api::Task] but without fields that do not transferred to CalDAV.
/// This class also flattens any relational info that cannot be transferred to CalDAV,
/// specifically converting project ids to the project names (likewise for sections).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoistTask {
    pub id: String,
    pub parent_id: Option<String>,
    pub content: String,
    pub description: String,
    pub project: Vec<String>,
    pub section: Option<String>,
    pub priority: i32,
    pub completed_at: Option<String>,
    pub added_at: String,
    pub updated_at: Option<String>,
    pub due: Option<Due>,
}

pub struct Todoist {
    client: TodoistWrapper,
    projects: HashMap<String, Project>,
    sections: HashMap<String, Section>,
    next_task_cursor: Option<String>,
    finished: bool,
}

impl Todoist {
    pub fn new(api_token: &str) -> Self {
        let client = TodoistWrapper::new(api_token.to_string());

        Self {
            client,
            projects: HashMap::new(),
            sections: HashMap::new(),
            next_task_cursor: None,
            finished: false,
        }
    }

    pub async fn get_all_tasks(&mut self) -> Result<Vec<TodoistTask>> {
        let mut all_tasks = Vec::new();
        loop {
            let mut tasks = self.get_next_tasks().await?;
            println!("Loaded {} tasks.", tasks.len());

            if tasks.is_empty() {
                println!("Finished loading tasks.");
                break;
            }

            all_tasks.append(&mut tasks);
        }

        Ok(all_tasks)
    }

    pub async fn get_next_tasks(&mut self) -> Result<Vec<TodoistTask>> {
        let tasks = self.query_next_tasks().await?;
        let mut result = Vec::with_capacity(tasks.len());
        for e in tasks {
            result.push(self.flatten_task(e).await?);
        }
        Ok(result)
    }

    async fn flatten_task(&mut self, task: Task) -> Result<TodoistTask> {
        let Task {
            id,
            user_id: _,
            content,
            description,
            project_id,
            section_id,
            parent_id,
            added_by_uid: _,
            assigned_by_uid: _,
            responsible_uid: _,
            labels: _,
            deadline: _,
            duration: _,
            checked,
            is_deleted,
            added_at,
            completed_at,
            completed_by_uid: _,
            updated_at,
            due,
            priority,
            child_order: _,
            note_count: _, // Not clear what the semantics of this field are
            day_order: _,
            is_collapsed: _,
        } = task;

        if completed_at.is_some() != checked {
            bail!("'checked' does not agree with 'completed_at'");
        }

        if is_deleted {
            bail!("task is deleted");
        }

        let project = {
            let mut project = Vec::new();
            project.push(self.get_project(project_id.as_str()).await?.clone());
            while let Some(ref parent_id) = project.last().unwrap().parent_id {
                let parent_project = self.get_project(parent_id.as_str()).await?;
                project.push(parent_project.clone());
            }

            project.into_iter().rev().map(|e| e.name).collect()
        };

        let section = if let Some(section_id) = section_id {
            let section = self.get_section(section_id.as_str()).await?;
            Some(section.name.clone())
        } else {
            None
        };

        let updated_at = updated_at
            // For some reason the API returns epoch start if the task has
            // never been updated.
            // In that case, the date is discarded.
            .filter(|e| e != "1970-01-01T00:00:00.000000Z");

        Ok(TodoistTask {
            id,
            parent_id,
            content,
            description,
            project,
            section,
            priority,
            completed_at,
            added_at,
            updated_at,
            due,
        })
    }

    async fn query_next_tasks(&mut self) -> Result<Vec<Task>> {
        if self.finished {
            return Ok(Vec::new());
        }

        const LIMIT: i32 = 64;
        let tasks = self
            .client
            .get_tasks(Some(LIMIT), self.next_task_cursor.take())
            .await?;
        self.next_task_cursor = tasks.next_cursor;
        if self.next_task_cursor.is_none() {
            self.finished = true;
        }
        Ok(tasks.results)
    }

    async fn get_project(&mut self, project_id: &str) -> Result<&Project> {
        if !self.projects.contains_key(project_id) {
            self.load_project(project_id).await?;
        }

        // Safety: load_project guarantees the project cache map is filled.
        let project = self.projects.get(project_id).unwrap();
        Ok(project)
    }

    async fn load_project(&mut self, project_id: &str) -> Result<()> {
        let project = self.client.get_project(project_id).await?;
        println!("Loaded project: {}", project.name);
        self.projects.insert(project_id.to_string(), project);
        Ok(())
    }

    async fn get_section(&mut self, section_id: &str) -> Result<&Section> {
        if !self.sections.contains_key(section_id) {
            self.load_section(section_id).await?;
        }

        // Safety: load_project guarantees the section cache map is filled.
        let section = self.sections.get(section_id).unwrap();
        Ok(section)
    }

    async fn load_section(&mut self, section_id: &str) -> Result<()> {
        let section = self.client.get_section(section_id).await?;
        println!("Loaded section: {}", section.name);
        self.sections.insert(section_id.to_string(), section);
        Ok(())
    }
}
