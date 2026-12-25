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
    #[error("A pasta precisa ser um repositório git. O git respondeu: {0}")]
    NotARepository(String),
    #[error("O repositório ainda não tem commits. Faça o primeiro e tente de novo.")]
    EmptyRepository,
    #[error("O repositório não está em uma branch. Troque para uma e tente de novo.")]
    DetachedHead,
    #[error("Falha no git: {0}")]
    Git(String),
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

/// React only gets the message, ready to display.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
