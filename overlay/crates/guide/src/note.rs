//! 보관함의 마크다운 노트를 그리기 좋은 덩어리로 푼다. 해석은 pulldown-cmark가 한다.

use pulldown_cmark::{BlockQuoteKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// 글 한 조각. 꾸밈이 같은 데까지 이어진다.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Words {
    pub text: String,
    pub bold: bool,
    pub code: bool,
    pub struck: bool,
    /// `Note::links`의 번호.
    pub link: Option<u16>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece {
    Words(Words),
    /// 글 사이에 끼는 작은 그림. 한 변의 길이가 같이 온다.
    Icon {
        name: String,
        size: u16,
    },
}

pub type Line = Vec<Piece>;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Block {
    Heading(u8, Line),
    Text(Line),
    /// 너비를 다 쓰는 큰 그림.
    Picture(String),
    /// 번호가 있으면 첫 번호.
    List(Option<u64>, Vec<Vec<Block>>),
    Quote(Tone, Vec<Block>),
    /// 첫 줄이 머리글이다.
    Table(Vec<Vec<Line>>),
    Code(String),
    Rule,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Link {
    /// 보관함의 다른 노트. (폴더, 이름)
    Note(String, String),
    Web(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
}

impl Note {
    pub fn parse(text: &str) -> Self {
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_GFM
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
        let mut reader = Reader {
            events: Parser::new_ext(text, options),
            links: Vec::new(),
        };
        let blocks = reader.blocks();
        Self {
            blocks,
            links: reader.links,
        }
    }

    /// 노트에 나오는 그림 이름 전부. 겹치는 것은 한 번만.
    pub fn pictures(&self) -> Vec<&str> {
        let mut all = Vec::new();
        gather(&self.blocks, &mut all);
        all.sort_unstable();
        all.dedup();
        all
    }
}

fn gather<'a>(blocks: &'a [Block], all: &mut Vec<&'a str>) {
    let line = |l: &'a Line, all: &mut Vec<&'a str>| {
        all.extend(l.iter().filter_map(|p| match p {
            Piece::Icon { name, .. } => Some(name.as_str()),
            Piece::Words(_) => None,
        }));
    };
    for b in blocks {
        match b {
            Block::Heading(_, l) | Block::Text(l) => line(l, all),
            Block::Picture(name) => all.push(name),
            Block::List(_, items) => items.iter().for_each(|i| gather(i, all)),
            Block::Quote(_, inner) => gather(inner, all),
            Block::Table(rows) => rows.iter().flatten().for_each(|l| line(l, all)),
            Block::Code(_) | Block::Rule => {}
        }
    }
}

struct Reader<'a> {
    events: Parser<'a>,
    links: Vec<Link>,
}

/// 읽는 중인 줄. 큰 그림이 나오면 앞의 글을 끊는다.
#[derive(Default)]
struct Open {
    line: Line,
    style: Words,
}

impl Open {
    fn push(&mut self, text: &str) {
        // 파일 이름에 못 써서 바꿔 둔 쌍점. 읽을 때는 원래 글자가 낫다.
        let text = &text.replace("：：", "::");
        if let Some(Piece::Words(last)) = self.line.last_mut() {
            let same = Words {
                text: String::new(),
                ..last.clone()
            };
            if same == self.style {
                last.text += text;
                return;
            }
        }
        self.line.push(Piece::Words(Words {
            text: text.clone(),
            ..self.style.clone()
        }));
    }

    /// 지금까지 모은 글을 문단으로 내놓는다.
    fn flush(&mut self, out: &mut Vec<Block>) {
        let blank = |p: &Piece| matches!(p, Piece::Words(w) if w.text.trim().is_empty());
        let line = std::mem::take(&mut self.line);
        if !line.iter().all(blank) {
            out.push(Block::Text(line));
        }
    }
}

impl Reader<'_> {
    /// 감싸는 것이 끝날 때까지 덩어리를 모은다.
    fn blocks(&mut self) -> Vec<Block> {
        let mut out = Vec::new();
        let mut open = Open::default();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(tag) => match tag {
                    Tag::Paragraph => open.flush(&mut out),
                    Tag::Heading { level, .. } => {
                        open.flush(&mut out);
                        let line = self.line(TagEnd::Heading(level));
                        out.push(Block::Heading(depth(level), line));
                    }
                    Tag::BlockQuote(kind) => {
                        open.flush(&mut out);
                        out.push(Block::Quote(tone(kind), self.blocks()));
                    }
                    Tag::List(first) => {
                        open.flush(&mut out);
                        let mut items = Vec::new();
                        while let Some(e) = self.events.next() {
                            match e {
                                Event::Start(Tag::Item) => items.push(self.blocks()),
                                Event::End(TagEnd::List(_)) => break,
                                _ => {}
                            }
                        }
                        out.push(Block::List(first, items));
                    }
                    Tag::Table(_) => {
                        open.flush(&mut out);
                        out.push(self.table());
                    }
                    Tag::CodeBlock(_) => {
                        open.flush(&mut out);
                        out.push(Block::Code(self.skip().trim_end().to_owned()));
                    }
                    // 노트 앞머리(YAML)와 HTML은 보여 줄 것이 아니다.
                    Tag::MetadataBlock(_) | Tag::HtmlBlock => {
                        self.skip();
                    }
                    other => self.inline(&Event::Start(other), &mut open, Some(&mut out)),
                },
                Event::End(TagEnd::Paragraph) => open.flush(&mut out),
                Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => break,
                Event::Rule => {
                    open.flush(&mut out);
                    out.push(Block::Rule);
                }
                other => self.inline(&other, &mut open, Some(&mut out)),
            }
        }
        open.flush(&mut out);
        out
    }

    /// `end`가 나올 때까지의 글 한 줄.
    fn line(&mut self, end: TagEnd) -> Line {
        let mut open = Open::default();
        while let Some(event) = self.events.next() {
            if event == Event::End(end) {
                break;
            }
            self.inline(&event, &mut open, None);
        }
        open.line
    }

    fn table(&mut self) -> Block {
        let mut rows: Vec<Vec<Line>> = Vec::new();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
                Event::Start(Tag::TableCell) => {
                    let line = self.line(TagEnd::TableCell);
                    if let Some(row) = rows.last_mut() {
                        row.push(line);
                    }
                }
                Event::End(TagEnd::Table) => break,
                _ => {}
            }
        }
        Block::Table(rows)
    }

    /// 방금 연 것이 닫힐 때까지 건너뛰고, 그 안의 글만 모은다.
    fn skip(&mut self) -> String {
        let (mut text, mut depth) = (String::new(), 1);
        for event in self.events.by_ref() {
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Event::Text(t) => text += &t,
                _ => {}
            }
        }
        text
    }

    /// 줄 안에서 나오는 것. `out`이 있으면 큰 그림을 따로 떼어 놓을 수 있다.
    fn inline(&mut self, event: &Event, open: &mut Open, out: Option<&mut Vec<Block>>) {
        match event {
            Event::Text(t) => open.push(t),
            Event::Code(t) => {
                open.style.code = true;
                open.push(t);
                open.style.code = false;
            }
            Event::SoftBreak => open.push(" "),
            Event::HardBreak => open.push("\n"),
            Event::InlineHtml(t) if t.starts_with("<br") => open.push("\n"),
            Event::Start(Tag::Strong) => open.style.bold = true,
            Event::End(TagEnd::Strong) => open.style.bold = false,
            Event::Start(Tag::Strikethrough) => open.style.struck = true,
            Event::End(TagEnd::Strikethrough) => open.style.struck = false,
            Event::Start(Tag::Link { dest_url, .. }) => {
                self.links.push(link(dest_url));
                open.style.link = u16::try_from(self.links.len() - 1).ok();
            }
            Event::End(TagEnd::Link) => open.style.link = None,
            Event::Start(Tag::Image { dest_url, .. }) => {
                let name = file(dest_url);
                // 그림 설명이 숫자면 그 크기의 아이콘이다.
                let size = self.skip().trim().parse().ok();
                match (size, out) {
                    (Some(size), _) => open.line.push(Piece::Icon { name, size }),
                    (None, Some(out)) => {
                        open.flush(out);
                        out.push(Block::Picture(name));
                    }
                    (None, None) => open.line.push(Piece::Icon { name, size: 40 }),
                }
            }
            _ => {}
        }
    }
}

fn depth(level: HeadingLevel) -> u8 {
    level as u8
}

fn tone(kind: Option<BlockQuoteKind>) -> Tone {
    match kind {
        None => Tone::Plain,
        Some(BlockQuoteKind::Note) => Tone::Note,
        Some(BlockQuoteKind::Tip) => Tone::Tip,
        Some(BlockQuoteKind::Important) => Tone::Important,
        Some(BlockQuoteKind::Warning) => Tone::Warning,
        Some(BlockQuoteKind::Caution) => Tone::Caution,
    }
}

fn link(url: &str) -> Link {
    if url.contains("://") {
        return Link::Web(url.to_owned());
    }
    let path = file(url);
    let path = path.split('#').next().unwrap_or("");
    let (folder, name) = path.split_once('/').unwrap_or(("", path));
    Link::Note(
        folder.to_owned(),
        name.strip_suffix(".md").unwrap_or(name).to_owned(),
    )
}

/// `../_첨부/기프트/깨진%20안경.webp` → `기프트/깨진 안경.webp`
fn file(url: &str) -> String {
    let mut bytes = Vec::with_capacity(url.len());
    let mut rest = url.as_bytes();
    while let [first, tail @ ..] = rest {
        let hex = (*first == b'%')
            .then(|| std::str::from_utf8(tail.get(..2)?).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        bytes.push(hex.unwrap_or(*first));
        rest = if hex.is_some() { &tail[2..] } else { tail };
    }
    let path = String::from_utf8_lossy(&bytes);
    let mut parts: Vec<&str> = path.rsplit('/').take(2).collect();
    parts.reverse();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Piece {
        Piece::Words(Words {
            text: text.into(),
            ..Words::default()
        })
    }

    #[test]
    fn a_guide_note_becomes_blocks() {
        let note = Note::parse(
            "---\n덱: 가\n---\n\n# 제목\n\n> [!WARNING]\n> **미확인**\n>\n> - 하나\n> - 둘\n\n\
             ![공략표](../_첨부/공략/가%20-%2015층%201.png)\n\n---\n",
        );
        let bold = Piece::Words(Words {
            text: "미확인".into(),
            bold: true,
            ..Words::default()
        });
        assert_eq!(
            note.blocks,
            [
                Block::Heading(1, vec![words("제목")]),
                Block::Quote(
                    Tone::Warning,
                    vec![
                        Block::Text(vec![bold]),
                        Block::List(
                            None,
                            vec![
                                vec![Block::Text(vec![words("하나")])],
                                vec![Block::Text(vec![words("둘")])],
                            ]
                        ),
                    ]
                ),
                Block::Picture("공략/가 - 15층 1.png".into()),
                Block::Rule,
            ]
        );
    }

    #[test]
    fn table_cells_keep_icons_and_links() {
        let note = Note::parse(
            "| 완성 | 재료 |\n| --- | --- |\n\
             | ![32](../_첨부/기프트/굴레.webp) [굴레](../에고기프트/굴레.md) Ⅳ | <https://a.b/c> |\n",
        );
        let [Block::Table(rows)] = &note.blocks[..] else {
            panic!("{note:?}");
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[1][0][0],
            Piece::Icon {
                name: "기프트/굴레.webp".into(),
                size: 32
            }
        );
        assert_eq!(
            note.links,
            [
                Link::Note("에고기프트".into(), "굴레".into()),
                Link::Web("https://a.b/c".into())
            ]
        );
        assert_eq!(note.pictures(), ["기프트/굴레.webp"]);
    }

    #[test]
    fn names_with_percent_signs_are_decoded() {
        assert_eq!(
            file("../_첨부/기프트/회중시계：%20타입%20E.webp"),
            "기프트/회중시계： 타입 E.webp"
        );
        assert_eq!(file("a/100%.webp"), "a/100%.webp");
    }
}
