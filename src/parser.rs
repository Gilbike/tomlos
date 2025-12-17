use std::{
    fs::File,
    io::{self, Read},
};

use crate::toml::TOML;

#[derive(Default)]
pub struct Parser {
    state: ParserState,
    result: TOML,
    parsing_key: String,
}

impl Parser {
    pub fn parse_from_file(&mut self, path: &str) -> io::Result<()> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        self.parse_from_string(&contents);

        Ok(())
    }

    pub fn parse_from_string(&mut self, contents: &str) {
        contents.chars().for_each(|character| match character {
            '\n' | '\r' => self.parse_new_line(),
            _ => {
                let appendant = self.parse_ascii(character);

                if let None = appendant {
                    return;
                }

                match self.state {
                    ParserState::ExpectingKey => self
                        .parsing_key
                        .push(appendant.expect("Appendant character is missing")),
                    _ => {}
                }
            }
        });
    }

    fn parse_new_line(&mut self) {
        self.state = ParserState::ExpectingKey;

        // TODO: REMOVE TEMP KEY SAVING
        self.result.add_key(&self.parsing_key);
        self.parsing_key.clear();
    }

    fn parse_ascii(&mut self, character: char) -> Option<char> {
        // we dont care about comments
        if self.state == ParserState::InComment {
            return None;
        }

        match character {
            '#' => {
                self.state = ParserState::InComment;
                None
            }
            _ => Some(character),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ParserState {
    ExpectingKey,
    InComment,

    #[cfg(test)]
    TestMode,
}

impl Default for ParserState {
    fn default() -> Self {
        Self::ExpectingKey
    }
}

#[cfg(test)]
mod test {
    use super::*;

    // fn parse_new_line
    #[test]
    fn new_line_character_resets_state() {
        let mut parser = Parser::default();
        parser.state = ParserState::TestMode;

        parser.parse_from_string("invalid_toml\n");

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    #[test]
    fn new_line_after_comment_resets_state() {
        let mut parser = Parser::default();

        parser.parse_from_string("# toml comment\n");

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    // fn parse_ascii
    #[test]
    fn detects_comments() {
        let mut parser = Parser::default();
        parser.state = ParserState::TestMode;

        parser.parse_from_string("invalid_toml # toml comment");

        assert_eq!(parser.state, ParserState::InComment);
    }

    #[test]
    fn detects_single_key() {
        let mut parser = Parser::default();

        parser.parse_from_string("toml_key");

        assert_eq!(&parser.parsing_key, "toml_key");
    }

    #[test]
    fn detects_multiple_keys() {
        let mut parser = Parser::default();

        parser.parse_from_string("toml_key\nanother_key\n");

        assert_eq!(parser.result.get_keys(), &vec!["toml_key", "another_key"]);
    }
}
