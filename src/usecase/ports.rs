/// Port hashing password. Implementasi konkret (bcrypt) berada di lapisan
/// infrastructure sehingga usecase tidak terikat library tertentu.
pub trait PasswordHasher: Send + Sync {
    fn hash(&self, password: &str) -> Result<String, String>;
    fn verify(&self, password: &str, hash: &str) -> bool;
}
