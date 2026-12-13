//! The texts of the `alerts` line (`alerts.rs`, task 0520): English and Ukrainian side by side.

texts! {
    ALERTS_NAME: "alerts" => "сповіщення";
    ALERTS_OFF: "off: no push is sent" => "вимкнено: push не надсилається";
    ALERTS_ON: "on: pushes go to {host}" => "увімкнено: push надсилається на {host}";
    ALERTS_NO_URL: "enabled, but alerts.webhook_url is not set: no push can go"
        => "увімкнено, але alerts.webhook_url не задано: push надіслати не можна";
    ALERTS_NO_URL_FIX: "set alerts.webhook_url to the URL of your ntfy topic (see docs/INSTALL.md, Daily use)"
        => "задайте alerts.webhook_url: адресу вашої теми ntfy (див. docs/INSTALL.md, розділ Daily use)";
    ALERTS_BAD_URL: "enabled, but alerts.webhook_url is not a valid http:// or https:// address: no push can go"
        => "увімкнено, але alerts.webhook_url не є дійсною адресою http:// або https://: push надіслати не можна";
    ALERTS_BAD_URL_FIX: "write it as https://<host>/<topic>, without a login or spaces"
        => "запишіть її як https://<host>/<topic>, без імені користувача й пробілів";
    ALERTS_DIGEST_OFF: "alerts are off, but digest = \"{digest}\": no digest is sent"
        => "сповіщення вимкнено, але digest = \"{digest}\": дайджест не надсилається";
    ALERTS_DIGEST_OFF_FIX: "set alerts.enabled = true and alerts.webhook_url, or set alerts.digest = \"off\""
        => "задайте alerts.enabled = true та alerts.webhook_url, або alerts.digest = \"off\"";
}
