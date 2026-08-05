use anyhow::{Result, bail, ensure};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use icalendar::{Component, EventLike, Todo};
use todoist_api::Due;

use crate::todoist::{
    TodoistTask,
    recurrence::{self},
};

impl TryFrom<TodoistTask> for Todo {
    type Error = anyhow::Error;

    fn try_from(input: TodoistTask) -> Result<Self, Self::Error> {
        let TodoistTask {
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
        } = input;

        let mut result = Todo::new();
        result.uid(&id).summary(&content).description(&description);

        let mut categories = project.join(":");
        if let Some(section) = section {
            categories.push(':');
            categories.push_str(section.as_str());
        }
        result.add_property("CATEGORIES", categories);

        let priority = match priority {
            1 => None, // No priority in todoist => no priority set.
            2 => Some(3),
            3 => Some(2),
            4 => Some(1),
            e => bail!("Unexpected priority value '{e}' in TodoistTask"),
        };
        if let Some(priority) = priority {
            result.priority(priority);
        }

        if let Some(completed_at) = completed_at {
            let completed_at = DateTime::parse_from_rfc3339(&completed_at)?;
            result.completed(completed_at.into());
        }

        if let Some(updated_at) = updated_at {
            let updated_at = DateTime::parse_from_rfc3339(&updated_at)?;
            result.last_modified(updated_at.into());
        }

        let added_at = DateTime::parse_from_rfc3339(&added_at)?;
        result.created(added_at.into());

        if let Some(parent_id) = parent_id {
            result.add_property("RELATED-TO:", parent_id.as_str());
        }

        if let Some(due) = due {
            let Due {
                string,
                date,
                is_recurring,
                datetime,
                timezone,
                lang,
            } = due;

            ensure!(datetime.is_none(), "'datetime' should be null");
            ensure!(
                timezone.is_none(),
                "non-null value for 'timezone' not implemented"
            );
            ensure!(
                lang.is_none_or(|e| e.as_str() == "en"),
                "Langauge other than 'en' not implemented"
            );

            if is_recurring {
                fill_rrule(&mut result, string, date.clone())?;
            } else if let Ok(date_time) = NaiveDateTime::parse_from_str(&date, "%Y-%m-%dT%H:%M:%S")
            {
                result.due(date_time);
            } else if let Ok(date) = NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
                result.due(date);
            } else {
                bail!("Failed to parse date: {date}");
            }
        }

        Ok(result.done())
    }
}

fn fill_rrule(todo: &mut Todo, input: String, date: String) -> Result<()> {
    // HACK: Reduce completion date recurrence to standard recurrence
    let input = input.replace("every!", "every");

    let recurrence: recurrence::Recurrence = input.parse()?;

    if let Ok(date_time) = NaiveDateTime::parse_from_str(&date, "%Y-%m-%dT%H:%M:%S") {
        todo.starts(date_time);
    } else if let Ok(date) = NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
        todo.starts(date);
    } else {
        bail!("could not parse date of recurring event: {}", date);
    }

    todo.recurrence(recurrence.try_into()?)?;

    Ok(())
}
