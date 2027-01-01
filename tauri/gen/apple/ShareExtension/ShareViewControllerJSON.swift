import UIKit

/// JSON string escaping for the share-intake payload, extracted from
/// `ShareViewController` without behavior change (uwuwu#3493).
extension ShareViewController {
    func escapeJSON(_ value: String) -> String {
        var escaped = ""
        for ch in value.unicodeScalars {
            switch ch {
            case "\"": escaped += "\\\"" 
            case "\\": escaped += "\\\\"
            case "\n": escaped += "\\n"
            case "\r": escaped += "\\r"
            case "\t": escaped += "\\t"
            default:
                if ch.value < 0x20 {
                    escaped += String(format: "\\u%04x", ch.value)
                } else {
                    escaped.unicodeScalars.append(ch)
                }
            }
        }
        return "\"\(escaped)\""
    }
}
