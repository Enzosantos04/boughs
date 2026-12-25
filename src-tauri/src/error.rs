use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Pasta inválida: {0}")]
    InvalidDirectory(String),
    #[error("{0} ainda não está disponível")]
    AgentUnavailable(&'static str),
    #[error("Sessão não encontrada")]
    SessionNotFound,
    #[error("A sessão já foi encerrada")]
    SessionClosed,
    #[error("Encerre a sessão antes de remover")]
    SessionRunning,
    #[error("Não encontrei o `{0}`. Instale e tente de novo.")]
    ExecutableNotFound(&'static str),
    #[error(
        "O Claude Code instalado é {found}. A versão mínima é {minimum}: rode `claude update`."
    )]
    ClaudeOutdated { found: String, minimum: String },
    #[error("Não consegui ler a versão do Claude Code: {0}")]
    ClaudeVersion(String),
    #[error("Falha no terminal: {0}")]
    Pty(String),
    #[error("Falha no banco de dados: {0}")]
    Database(String),
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

/// O React recebe só a mensagem, pronta para mostrar.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
