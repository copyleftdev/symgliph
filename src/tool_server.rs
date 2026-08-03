use std::io::{self, BufRead, Write};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AdaptiveContextRequest, ContextEngine, ContextRequest};

/// Serve newline-delimited JSON-RPC requests for model/tool integrations.
///
/// Supported methods are `context.describe`, `context.pack`,
/// `context.adaptive`, and `context.proof`. Application errors are returned as
/// JSON-RPC errors without terminating the stream; only reader or writer
/// failures stop the server.
///
/// # Errors
///
/// Returns an I/O error when the request stream cannot be read or a response
/// cannot be written.
pub fn serve_jsonl<R: BufRead, W: Write>(
    engine: &ContextEngine,
    reader: R,
    mut writer: W,
) -> io::Result<()> {
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<RpcRequest>(&line) {
            Ok(request) => dispatch(engine, request),
            Err(error) => RpcResponse::error(Value::Null, -32700, error.to_string()),
        };
        serde_json::to_writer(&mut writer, &response).map_err(io::Error::other)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[serde(default)]
    jsonrpc: String,
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i32,
    message: String,
}

impl RpcResponse {
    fn result(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    fn error(id: Value, code: i32, message: String) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(RpcError { code, message }),
        }
    }
}

fn dispatch(engine: &ContextEngine, request: RpcRequest) -> RpcResponse {
    if request.jsonrpc != "2.0" {
        return RpcResponse::error(request.id, -32600, "jsonrpc must be 2.0".to_owned());
    }
    let result = match request.method.as_str() {
        "context.describe" => Ok(json!({
            "schema": "symgliph.tools/v1",
            "corpus_root": engine.manifest().root,
            "semantic_root": engine.manifest().semantics.root,
            "files": engine.manifest().summary.files,
            "nodes": engine.manifest().semantics.summary.nodes,
            "tokenizer": "o200k_base",
            "methods": ["context.describe", "context.pack", "context.adaptive", "context.proof"]
        })),
        "context.adaptive" => serde_json::from_value::<AdaptiveContextRequest>(request.params)
            .map_err(|error| (-32602, error.to_string()))
            .and_then(|params| {
                engine
                    .pack_adaptive(&params)
                    .and_then(|result| serde_json::to_value(result).map_err(Into::into))
                    .map_err(|error| (-32000, error.to_string()))
            }),
        "context.pack" | "context.proof" => {
            serde_json::from_value::<ContextRequest>(request.params)
                .map_err(|error| (-32602, error.to_string()))
                .and_then(|params| {
                    if request.method == "context.pack" {
                        engine
                            .pack(&params)
                            .and_then(|packet| serde_json::to_value(packet).map_err(Into::into))
                    } else {
                        engine
                            .prove(&params)
                            .and_then(|proof| serde_json::to_value(proof).map_err(Into::into))
                    }
                    .map_err(|error| (-32000, error.to_string()))
                })
        }
        _ => Err((-32601, format!("method not found: {}", request.method))),
    };
    match result {
        Ok(value) => RpcResponse::result(request.id, value),
        Err((code, message)) => RpcResponse::error(request.id, code, message),
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Cursor, sync::Arc};

    use serde_json::Value;
    use tempfile::tempdir;

    use super::*;
    use crate::{ADAPTIVE_CONTEXT_SCHEMA_V1, CorpusBuilder};

    #[test]
    fn serves_describe_pack_and_errors_without_stopping_the_stream() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            b"pub fn context_glyph() -> u8 { 42 }",
        )
        .unwrap();
        let manifest = Arc::new(CorpusBuilder::new(directory.path()).build().unwrap());
        let engine = ContextEngine::new(directory.path(), manifest);
        let requests = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"context.describe\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"missing\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"context.pack\",\"params\":{\"query\":\"context_glyph\",\"max_tokens\":400,\"max_nodes\":2}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"context.adaptive\",\"params\":{\"query\":\"context_glyph\",\"min_tokens\":400,\"max_tokens\":800,\"token_step\":200,\"min_nodes\":1,\"max_nodes\":2,\"node_step\":1,\"min_query_term_coverage_bps\":10000,\"min_evidence\":1}}\n"
        );
        let mut output = Vec::new();
        serve_jsonl(&engine, Cursor::new(requests), &mut output).unwrap();
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();

        assert_eq!(responses.len(), 4);
        assert_eq!(responses[0]["result"]["tokenizer"], "o200k_base");
        assert_eq!(responses[1]["error"]["code"], -32601);
        assert_eq!(
            responses[2]["result"]["evidence"].as_array().unwrap().len(),
            1
        );
        assert!(responses[2]["result"]["prompt_tokens"].as_u64().unwrap() <= 400);
        assert_eq!(responses[3]["result"]["schema"], ADAPTIVE_CONTEXT_SCHEMA_V1);
        assert!(responses[3]["result"]["selected_round"].as_u64().unwrap() >= 1);
    }
}
