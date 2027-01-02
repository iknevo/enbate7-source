// enbate7-helper: the parts of Enbate7 that need Swift-only Apple frameworks.
//
//   enbate7-helper devices                               cabled iPhones/iPads (USB registry) as JSON
//   enbate7-helper mirror --out FILE.mov [--device ID] [--microphone UID --microphone-name NAME | --no-microphone]
//                                                       live mirror window + native recording (JSON lines)
//   enbate7-helper transcribe FILE [--locale ID]          SpeechAnalyzer transcript with word timings
//   enbate7-helper speech-model [--install] [--locale ID] the speech model's status; install it (JSON lines)
//   enbate7-helper frames MOVIE --out-dir DIR (--every MS | --at MS,MS…) [--max-edge PX]
//   enbate7-helper audio MOVIE OUT.wav                   16 kHz mono PCM of every audio track, mixed
//   enbate7-helper probe MOVIE                           duration and video size
//   enbate7-helper permissions                           what Enbate7 has been granted, as JSON
//
// Every timestamp in the output is integer milliseconds. Enbate7 drives the long-running
// `mirror` command over stdin (`stop`, `cancel`) and reads its events from stdout.

import AppKit
import Foundation

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data("enbate7-helper: \(message)\n".utf8))
  exit(1)
}

struct HelperError: LocalizedError {
  let errorDescription: String?
  init(_ message: String) { errorDescription = message }
}

func option(_ name: String, in arguments: [String]) -> String? {
  guard let index = arguments.firstIndex(of: name), index + 1 < arguments.count else { return nil }
  return arguments[index + 1]
}

/// Runs async work from a synchronous entry point, keeping the main queue free for AVFoundation.
func runAsync(_ body: @escaping () async throws -> Void) -> Never {
  Task {
    do {
      try await body()
      exit(0)
    } catch {
      fail(error.localizedDescription)
    }
  }
  dispatchMain()
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments.first {
case "devices":
  emit(Phone.cabled())
case "mirror":
  let preview = arguments.contains("--preview")
  let hidden = arguments.contains("--hidden")
  let out = option("--out", in: arguments).map { URL(filePath: $0) }
  if !preview && out == nil { fail("mirror needs --out FILE.mov or --preview") }
  Mirror.run(
    output: out, previewOnly: preview, hiddenPreview: hidden, deviceID: option("--device", in: arguments),
    microphone: option("--microphone", in: arguments).map { ($0, option("--microphone-name", in: arguments) ?? $0) },
    narration: !arguments.contains("--no-microphone")
  )
case "transcribe":
  guard arguments.count >= 2 else { fail("transcribe needs a file") }
  runAsync { emit(try await Transcriber.transcribe(URL(filePath: arguments[1]), preferred: option("--locale", in: arguments))) }
case "speech-model":
  let install = arguments.contains("--install")
  runAsync { await SpeechModel.run(install: install, preferred: option("--locale", in: arguments)) }
case "frames":
  guard arguments.count >= 2, let dir = option("--out-dir", in: arguments) else {
    fail("frames needs MOVIE --out-dir DIR (--every MS | --at MS,MS…)")
  }
  let maxEdge = option("--max-edge", in: arguments).flatMap(Int.init) ?? 0
  let every = option("--every", in: arguments).flatMap(Int.init)
  let at = option("--at", in: arguments)?.split(separator: ",").compactMap { Int($0) }
  runAsync {
    emit(try await Media.frames(movie: URL(filePath: arguments[1]), outDir: URL(filePath: dir), everyMs: every, atMs: at, maxEdge: maxEdge))
  }
case "audio":
  guard arguments.count >= 3 else { fail("audio needs MOVIE OUT.wav") }
  runAsync { emit(try await Media.exportAudio(movie: URL(filePath: arguments[1]), wav: URL(filePath: arguments[2]))) }
case "probe":
  guard arguments.count >= 2 else { fail("probe needs MOVIE") }
  runAsync { emit(try await Media.probe(URL(filePath: arguments[1]))) }
case "permissions":
  emit(Permissions.statuses())
default:
  fail("usage: enbate7-helper devices|mirror|transcribe|speech-model|frames|audio|probe|permissions …")
}