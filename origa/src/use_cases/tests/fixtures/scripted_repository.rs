//! Репозиторий с запрограммированными отказами: обвязка для проверки
//! политики ошибок юскейсов (uwuwu#3104). Первые `fail_first_saves`
//! сохранений возвращают ошибку; чтения по номерам возвращают ошибку
//! или «нет пользователя». Остальные вызовы уходят в память.

use std::sync::atomic::{AtomicUsize, Ordering};

use ulid::Ulid;

use crate::domain::{OrigaError, User};
use crate::traits::UserRepository;

use super::in_memory_repository::InMemoryUserRepository;

/// Номера чтений (с единицы) с особым исходом.
#[derive(Debug, Default)]
pub struct ReadScript {
    /// Чтение, которое возвращает ошибку.
    pub fail_read: Option<usize>,
    /// Чтение, которое возвращает «нет пользователя».
    pub none_read: Option<usize>,
}

pub struct ScriptedRepo {
    inner: InMemoryUserRepository,
    reads: AtomicUsize,
    saves: AtomicUsize,
    read_script: ReadScript,
    fail_first_saves: usize,
}

impl ScriptedRepo {
    pub fn new(user: User, read_script: ReadScript, fail_first_saves: usize) -> Self {
        Self {
            inner: InMemoryUserRepository::with_user(user),
            reads: AtomicUsize::new(0),
            saves: AtomicUsize::new(0),
            read_script,
            fail_first_saves,
        }
    }

    /// Число чтений пользователя на момент вызова.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    pub fn inner(&self) -> &InMemoryUserRepository {
        &self.inner
    }
}

impl UserRepository for ScriptedRepo {
    async fn get_current_user(&self) -> Result<Option<User>, OrigaError> {
        let read_number = self.reads.fetch_add(1, Ordering::SeqCst) + 1;
        if self.read_script.fail_read == Some(read_number) {
            return Err(OrigaError::CurrentUserNotExist);
        }
        if self.read_script.none_read == Some(read_number) {
            return Ok(None);
        }
        self.inner.get_current_user().await
    }

    async fn save(&self, user: &User) -> Result<(), OrigaError> {
        let save_number = self.saves.fetch_add(1, Ordering::SeqCst) + 1;
        if save_number <= self.fail_first_saves {
            return Err(OrigaError::CurrentUserNotExist);
        }
        self.inner.save(user).await
    }

    async fn delete(&self, user_id: Ulid) -> Result<(), OrigaError> {
        self.inner.delete(user_id).await
    }
}
