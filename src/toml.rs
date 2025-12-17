#[derive(Default)]
pub struct TOML {
    keys: Vec<String>,
}

impl TOML {
    pub fn add_key(&mut self, key: &str) {
        self.keys.push(key.to_owned());
    }

    pub fn get_keys(&self) -> &Vec<String> {
        &self.keys
    }
}
