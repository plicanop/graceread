use graceread_lib::{request_sarvam, ChatMessage};


#[tokio::main]
async fn main() {

    println!("====================================");
    println!("       GRACEREAD - SARVAM 105B");
    println!("====================================");

    // Read optional prompt from terminal arguments.
    let prompt = std::env::args()
        .skip(1)
        .collect::<Vec<String>>()
        .join(" ");

    // Use a default prompt if none was provided.
    let prompt = if prompt.trim().is_empty() {
        "Hello Grace! Introduce yourself briefly."
            .to_string()
    } else {
        prompt
    };

    println!("\nUser: {}", prompt);

    println!("\nConnecting to Sarvam 105B...");

    // Prepare conversation.
    let messages = vec![
        ChatMessage::new("user", prompt)
    ];

    // Send request to Sarvam.
    match request_sarvam(messages).await {

        Ok(response) => {

            println!("\n------------------------------------");

            println!("Model: {}", response.model);

            println!("------------------------------------");

            println!("\nGrace:\n");

            println!("{}", response.content);

            println!("\n------------------------------------");

            println!("SUCCESS: Sarvam API integration works!");

        }

        Err(error) => {

            eprintln!("\nSARVAM REQUEST FAILED");

            eprintln!("{}", error);

            std::process::exit(1);
        }
    }
}