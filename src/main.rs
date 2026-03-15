use crossterm::{
    ExecutableCommand, Terminal,
    event::{self, Event, KeyCode},
    execute,
    terminal::disable_raw_mode,
};
use ratatui::{
    Frame,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph, TextInput},
};

struct App {
    messages: Vec<String>,
    input: String,
}

impl App {
    fn new() -> Self {
        App {
            messages: vec!["Hello! Ask me anything.".to_string()],
            input: String::new(),
        }
    }

    fn update(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char(c) => self.input.push(c),
            KeyCode::Backspace => self.input.pop(),
            KeyCode::Enter => {
                if !self.input.is_empty() {
                    self.messages.push(format!("You: {}", self.input));
                    // TODO: Call AI model here (placeholder)
                    self.messages.push("AI: Thinking...".to_string());
                    self.input.clear();
                }
            }
            _ => {}
        }
    }

    fn draw(&self, frame: &mut Frame) {
        let size = frame.size();

        // Main chat area
        let inner = Rect {
            x: 1,
            y: 1,
            width: size.width.saturating_sub(2),
            height: size.height.saturating_sub(2),
        };

        // Messages
        let messages_block = Block::default()
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::DarkGray));
        frame.render_widget(messages_block, inner);

        for (i, msg) in self.messages.iter().enumerate() {
            let paragraph = Paragraph::new(msg)
                .block(Block::default().borders(Borders::NONE))
                .style(Style::default().fg(Color::White));
            frame.render_widget(
                paragraph,
                Rect {
                    x: 2,
                    y: i as u16 + 1,
                    width: size.width.saturating_sub(4),
                    height: 1,
                },
            );
        }

        // Input field
        let input_block = Block::default()
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::Black));
        frame.render_widget(
            input_block,
            Rect {
                x: 2,
                y: size.height.saturating_sub(3),
                width: size.width.saturating_sub(4),
                height: 1,
            },
        );

        let input_paragraph = Paragraph::new(self.input.as_str())
            .block(Block::default().borders(Borders::NONE))
            .style(Style::default().fg(Color::White));
        frame.render_widget(
            input_paragraph,
            Rect {
                x: 3,
                y: size.height.saturating_sub(2),
                width: size.width.saturating_sub(6),
                height: 1,
            },
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize terminal
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
    disable_raw_mode()?;

    // Setup Ratatui app
    let mut app = App::new();
    let mut last_key = None;

    loop {
        terminal.draw(|f| app.draw(f))?;

        if event::poll(crossterm::time::Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') {
                    break;
                }
                app.update(key.code);
            }
        }

        // Simulate AI response (for demo)
        if last_key != Some(KeyCode::Enter)
            && app
                .messages
                .last()
                .map_or(false, |s| s.contains("Thinking"))
        {
            let mut new_msg = "AI: Here's a placeholder response.".to_string();
            for c in new_msg.chars() {
                app.messages[app.messages.len() - 1] = format!(
                    "AI: {}",
                    String::from_utf8_lossy(&c.to_string().into_bytes()).trim()
                );
                terminal.draw(|f| app.draw(f))?;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        last_key = Some(key.code);
    }

    Ok(())
}
