//! The SOAP requests of the router reader. Each action that it can send is a value of [`Action`], and each one
//! only reads. (The router audit of a person has one more, `GetInfo`, and sends no other SOAP action.)

use super::HttpUrl;

/// A service of the router: its type and its control address, as the description gives them.
pub(crate) type Service = (String, String);

/// Every UPnP action that linkwatch can send while it records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    LinkProperties,
    BytesReceived,
    BytesSent,
    PacketsReceived,
    PacketsSent,
    StatusInfo,
    ExternalAddress,
    NatStatus,
    ConnectionType,
    IdleTime,
    /// One rule of the port list, with the place of the rule in the list.
    PortRule(u32),
    FirewallStatus,
}

impl Action {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Action::LinkProperties => "GetCommonLinkProperties",
            Action::BytesReceived => "GetTotalBytesReceived",
            Action::BytesSent => "GetTotalBytesSent",
            Action::PacketsReceived => "GetTotalPacketsReceived",
            Action::PacketsSent => "GetTotalPacketsSent",
            Action::StatusInfo => "GetStatusInfo",
            Action::ExternalAddress => "GetExternalIPAddress",
            Action::NatStatus => "GetNATRSIPStatus",
            Action::ConnectionType => "GetConnectionTypeInfo",
            Action::IdleTime => "GetIdleDisconnectTime",
            Action::PortRule(_) => "GetGenericPortMappingEntry",
            Action::FirewallStatus => "GetFirewallStatus",
        }
    }

    /// The HTTP request for this action of a service, and the address that it goes to.
    pub(crate) fn request(self, base: &HttpUrl, (service_type, control_path): &Service) -> (HttpUrl, String) {
        let name = self.name();
        let target = base.with_path(control_path);
        // The rest of the element of the action: its argument, if it has one.
        let rest = match self {
            Action::PortRule(index) => format!("><NewPortMappingIndex>{index}</NewPortMappingIndex></u:{name}>"),
            Action::LinkProperties
            | Action::BytesReceived
            | Action::BytesSent
            | Action::PacketsReceived
            | Action::PacketsSent
            | Action::StatusInfo
            | Action::ExternalAddress
            | Action::NatStatus
            | Action::ConnectionType
            | Action::IdleTime
            | Action::FirewallStatus => "/>".to_string(),
        };
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:{name} xmlns:u=\"{service_type}\"{rest}</s:Body></s:Envelope>"
        );
        let request = format!(
            "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{service_type}#{name}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            target.path,
            target.host,
            target.port,
            body.len()
        );
        (target, request)
    }
}
