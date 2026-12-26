use std::sync::Arc;

use forge_domain::{ServerName, ToolCallFull, ToolName, ToolOutput};

use crate::{McpService, McpWait};

pub struct McpExecutor<S> {
    services: Arc<S>,
}

impl<S: McpService> McpExecutor<S> {
    pub fn new(services: Arc<S>) -> Self {
        Self { services }
    }

    pub async fn execute(
        &self,
        server: &ServerName,
        input: ToolCallFull,
    ) -> anyhow::Result<ToolOutput> {
        self.services.execute_mcp(server, input).await
    }

    /// Returns the server that offers the tool, or `None` if the tool is not in
    /// the list that a chat gets.
    ///
    /// # Errors
    /// Returns an error if the list can't be read.
    pub async fn find_server(&self, tool_name: &ToolName) -> anyhow::Result<Option<ServerName>> {
        let mcp_servers = self.services.get_mcp_servers(McpWait::Briefly).await?;
        // Convert Claude Code format (mcp__{server}__{tool}) to the internal
        // legacy format (mcp_{server}_tool_{tool}) before checking, so
        // both name styles match.
        let legacy = tool_name.to_legacy_mcp_name();
        let server = mcp_servers.into_iter().find(|(_, tools)| {
            tools
                .iter()
                .any(|tool| tool.name == *tool_name || legacy.as_ref() == Some(&tool.name))
        });
        Ok(server.map(|(name, _)| name))
    }
}
