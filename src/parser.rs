use std::{
    fs::File,
    io::{self, Read},
};

use crate::toml::TOML;

type ParseResult<T> = Result<T, ParseError>;

#[derive(Debug)]
pub enum ParseError {
    WhitespaceInKey,
    KeyNotSpecified,

    DottedKeyUnsupported,
    QuotedKeyUnsupported,
}

#[derive(Default)]
pub struct Parser {
    state: ParserState,
    result: TOML,
    buffer: String,
}

impl Parser {
    pub fn parse_from_file(&mut self, path: &str) -> io::Result<()> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        self.parse_from_string(&contents);

        Ok(())
    }

    pub fn parse_from_string(&mut self, contents: &str) -> ParseResult<()> {
        contents
            .chars()
            .try_for_each(|character| self.parse_character(character))?;
        Ok(())
    }

    fn parse_character(&mut self, character: char) -> ParseResult<()> {
        match character {
            '\n' | '\r' => self.parse_new_line()?,
            '#' => self.parse_hashmark(),
            ' ' => self.parse_whitespace(),
            '=' => self.parse_equal_sign()?,
            _ => self.parse_ascii(character)?,
        }

        Ok(())
    }

    fn parse_new_line(&mut self) -> ParseResult<()> {
        self.state = ParserState::ExpectingKey;

        // TODO: REMOVE TEMP KEY SAVING
        self.result.add_key(&self.buffer);
        self.buffer.clear();

        Ok(())
    }

    fn parse_hashmark(&mut self) {
        self.state = ParserState::InComment;
    }

    fn parse_whitespace(&mut self) {
        match self.state {
            ParserState::ExpectingKey => self.state = ParserState::ExpectingEquals,
            _ => {}
        }
    }

    fn parse_equal_sign(&mut self) -> ParseResult<()> {
        match self.state {
            ParserState::ExpectingKey => {
                if self.buffer.is_empty() {
                    return Err(ParseError::KeyNotSpecified);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn parse_ascii(&mut self, character: char) -> ParseResult<()> {
        // we dont care about comments
        if self.state == ParserState::InComment || !character.is_ascii() {
            return Ok(());
        }

        match character {
            '.' => {
                if self.state == ParserState::ExpectingKey {
                    return Err(ParseError::DottedKeyUnsupported);
                }
            }
            '\'' => {
                if self.state == ParserState::ExpectingKey {
                    return Err(ParseError::QuotedKeyUnsupported);
                }
            }
            '"' => match self.state {
                ParserState::ExpectingKey => return Err(ParseError::QuotedKeyUnsupported),
                _ => {}
            },
            _ => match self.state {
                ParserState::ExpectingKey => self.buffer.push(character),
                ParserState::ExpectingEquals => return Err(ParseError::WhitespaceInKey),
                _ => {}
            },
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ParserState {
    ExpectingKey,
    ExpectingEquals,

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

        parser.parse_from_string("invalid_toml\n").unwrap();

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    #[test]
    fn new_line_after_comment_resets_state() {
        let mut parser = Parser::default();

        parser.parse_from_string("# toml comment\n").unwrap();

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    // fn parse_ascii
    #[test]
    fn detects_comments() {
        let mut parser = Parser::default();
        parser.state = ParserState::TestMode;

        parser
            .parse_from_string("invalid_toml # toml comment")
            .unwrap();

        assert_eq!(parser.state, ParserState::InComment);
    }

    #[test]
    fn detects_single_key() {
        let mut parser = Parser::default();

        parser.parse_from_string("toml_key").unwrap();

        assert_eq!(&parser.buffer, "toml_key");
    }

    #[test]
    fn detects_multiple_keys() {
        let mut parser = Parser::default();

        parser.parse_from_string("toml_key\nanother_key\n").unwrap();

        assert_eq!(parser.result.get_keys(), &vec!["toml_key", "another_key"]);
    }

    #[test]
    fn detects_whitespace_in_key() {
        let mut parser = Parser::default();

        let parse_result = parser.parse_from_string("invalid toml key");

        assert!(parse_result.is_err());
    }

    #[test]
    fn detects_missing_key() {
        let mut parser = Parser::default();

        let parse_result = parser.parse_from_string("= invalid toml row");

        assert!(parse_result.is_err());
    }

    #[test]
    fn detects_dotted_key() {
        let mut parser = Parser::default();

        let parse_result = parser.parse_from_string("invalid.tomlo.key = \"content\"");

        assert!(parse_result.is_err());
    }

    #[test]
    fn detects_quoted_key() {
        let mut parser = Parser::default();

        let parse_result = parser.parse_from_string("\"invalid_key\"");

        assert!(parse_result.is_err());
    }

    #[test]
    fn detects_single_quoted_key() {
        let mut parser = Parser::default();

        let parse_result = parser.parse_from_string("\'invalid_key\'");

        assert!(parse_result.is_err());
    }
}
