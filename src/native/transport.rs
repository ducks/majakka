//! Only the sync path opens a socket. No DNS, redirects or subscriptions.
use crate::{Error, Result};
use freenet_stdlib::{
    client_api::{ClientRequest, ContractRequest, ContractResponse, HostResponse, WebApi},
    prelude::ContractInstanceId,
};
use std::net::SocketAddr;
use tokio::net::TcpStream;
use tokio_tungstenite::{
    MaybeTlsStream, client_async_with_config, tungstenite::protocol::WebSocketConfig,
};

pub(super) const LIMIT: usize = 8 << 20;

pub(super) async fn connect(addr: SocketAddr) -> Result<WebApi> {
    if !addr.ip().is_loopback() || addr.port() == 0 {
        return Err(Error::Input);
    }
    let stream = TcpStream::connect(addr).await.map_err(|_| Error::Node)?;
    let url = format!("ws://{addr}/v1/contract/command?encodingProtocol=native");
    let config = WebSocketConfig::default()
        .max_message_size(Some(LIMIT + 4096))
        .max_frame_size(Some(LIMIT + 4096));
    let (socket, _) = client_async_with_config(url, MaybeTlsStream::Plain(stream), Some(config))
        .await
        .map_err(|_| Error::Node)?;
    Ok(WebApi::start(socket))
}

pub(super) trait ReadOnly {
    async fn get(&mut self, id: ContractInstanceId) -> Result<Vec<u8>>;
}
fn request(key: ContractInstanceId) -> ClientRequest<'static> {
    ClientRequest::ContractOp(ContractRequest::Get {
        key,
        return_contract_code: false,
        subscribe: false,
        blocking_subscribe: false,
    })
}
fn response(id: ContractInstanceId, reply: HostResponse) -> Result<Vec<u8>> {
    match reply {
        HostResponse::ContractResponse(ContractResponse::GetResponse { key, state, .. })
            if key.id() == &id && !state.as_ref().is_empty() && state.as_ref().len() <= LIMIT =>
        {
            Ok(state.as_ref().to_vec())
        }
        _ => Err(Error::Response),
    }
}
impl ReadOnly for WebApi {
    async fn get(&mut self, id: ContractInstanceId) -> Result<Vec<u8>> {
        self.send(request(id)).await.map_err(|_| Error::Node)?;
        response(id, self.recv().await.map_err(|_| Error::Node)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freenet_stdlib::prelude::{ContractCode, ContractKey, Parameters, WrappedState};
    #[test]
    fn only_get_exact_state() {
        let code = ContractCode::from(vec![1, 2, 3]);
        let key = ContractKey::from_params_and_code(Parameters::from(vec![]), &code);
        let id = *key.id();
        assert!(
            matches!(request(id),ClientRequest::ContractOp(ContractRequest::Get{
            key,subscribe:false,blocking_subscribe:false,return_contract_code:false
        }) if key==id)
        );
        let reply = |bytes| {
            HostResponse::ContractResponse(ContractResponse::GetResponse {
                key,
                contract: None,
                state: WrappedState::new(bytes),
            })
        };
        assert_eq!(response(id, reply(vec![42])).unwrap(), vec![42]);
        assert!(response(ContractInstanceId::new([2; 32]), reply(vec![42])).is_err());
        assert!(response(id, reply(vec![])).is_err());
        assert!(response(id, reply(vec![0; LIMIT + 1])).is_err());
    }
}
