import Foundation

func log(_ message: String) {
  FileHandle.standardError.write(Data("enbate7-helper: \(message)\n".utf8))
}

func nowMs() -> Int {
  Int((Date().timeIntervalSince1970 * 1000).rounded())
}

/// Writes one JSON line to standard output; shared by every helper command.
func emit(_ object: Any) {
  guard let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .withoutEscapingSlashes]) else { return }
  FileHandle.standardOutput.write(data + Data("\n".utf8))
}
