use std::collections::HashMap;

#[derive(Debug)]
pub enum TOMLValue {
    String(String),
}

#[derive(Default, Debug)]
pub struct TOML {
    keys: Vec<String>,
    values: HashMap<String, TOMLValue>,
}

impl TOML {
    // keys
    pub fn add_key(&mut self, key: &str) {
        self.keys.push(key.to_owned());
    }

    pub fn get_keys(&self) -> &Vec<String> {
        &self.keys
    }

    // values
    pub fn add_value(&mut self, key: &str, value: TOMLValue) {
        self.values.insert(key.to_owned(), value);
    }

    pub fn get_value(&self, key: &str) -> Option<&TOMLValue> {
        self.values.get(key)
    }

    pub fn get_value_mut(&mut self, key: &str) -> Option<&mut TOMLValue> {
        self.values.get_mut(key)
    }
}
