use anyhow::{Result, anyhow};
use fast_dav_rs::CalDavClient;
use icalendar::{Calendar, Component, Todo};

pub struct CalDav {
    client: CalDavClient,
    collection_url: String,
}

impl CalDav {
    pub async fn new(
        base_url: &str,
        collection_url: &str,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<Self> {
        Ok(Self {
            client: CalDavClient::new(base_url, username, password)?,
            collection_url: collection_url.to_string(),
        })
    }

    pub async fn add_task(&mut self, task: Todo) -> Result<()> {
        let uid = task.get_uid().ok_or(anyhow!("UID must be set"))?;
        let path = format!("{}/{}.ics", self.collection_url, uid);

        let request = Calendar::new().push(task).done();
        let response = self
            .client
            .put(path.as_str(), request.to_string().into())
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "CalDAV Server returned error response: {} - {}",
                response.status(),
                str::from_utf8(response.body())?
            ));
        }

        Ok(())
    }
}
