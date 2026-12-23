import AppKit

final class IconStore {
    static let shared = IconStore()
    private var cache: [String: NSImage] = [:]

    func icon(named name: String, size: NSSize = NSSize(width: 16, height: 16)) -> NSImage {
        let key = "\(name)_\(Int(size.width))x\(Int(size.height))"
        if let img = cache[key] {
            return img
        }

        var loaded: NSImage?
        if let resURL = Bundle.main.resourceURL {
            let iconURL = resURL.appendingPathComponent("Icons").appendingPathComponent(name)
            if FileManager.default.fileExists(atPath: iconURL.path) {
                loaded = NSImage(contentsOf: iconURL)
            }
        }
        if loaded == nil {
            // Fallback when running unbundled during dev
            let fallback = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
                .appendingPathComponent("../assets")
                .appendingPathComponent(name)
            loaded = NSImage(contentsOf: fallback)
        }

        let img = loaded ?? NSImage(size: size)
        img.size = size
        cache[key] = img
        return img
    }

    func icon(forNodeKind kind: UInt8) -> NSImage {
        let filename: String
        switch kind {
        case 0:  filename = "folder-open.png"
        case 1:  filename = "box.png"
        case 2:  filename = "wooden-box.png"
        case 3:  filename = "wooden-box.png"
        case 4:  filename = "box.png"
        case 5:  filename = "block.png"
        case 6:  filename = "box.png"
        case 11: filename = "document-attribute-b.png"
        case 12: filename = "document-attribute-s.png"
        case 13: filename = "document-attribute-i.png"
        case 14: filename = "document-attribute-l.png"
        case 15: filename = "document-attribute-f.png"
        case 16: filename = "document-attribute-d.png"
        case 17: filename = "edit-code-b.png"
        case 18: filename = "edit-small-caps.png"
        case 19: filename = "edit-list.png"
        case 20: filename = "folder-open.png"
        case 21: filename = "edit-code-i.png"
        case 22: filename = "edit-code-l.png"
        case 23: filename = "edit-code-s.png"
        default: filename = "document-attribute-b.png"
        }
        return icon(named: filename)
    }
}

enum Theme {
    static let windowBg = NSColor(srgbRed: 0.118, green: 0.122, blue: 0.133, alpha: 1.0)     // #1E1F22
    static let treeBg = NSColor(srgbRed: 0.102, green: 0.106, blue: 0.118, alpha: 1.0)       // #1A1B1E
    static let chromeBg = NSColor(srgbRed: 0.149, green: 0.157, blue: 0.176, alpha: 1.0)     // #26282D
    static let cardBg = NSColor(srgbRed: 0.129, green: 0.137, blue: 0.157, alpha: 1.0)       // #212328
    static let border = NSColor(srgbRed: 0.212, green: 0.227, blue: 0.259, alpha: 1.0)       // #363A42
    static let prefixText = NSColor(srgbRed: 0.847, green: 0.871, blue: 0.914, alpha: 1.0)   // #D8DEE9
    static let numberText = NSColor(srgbRed: 0.475, green: 0.753, blue: 1.0, alpha: 1.0)     // #79C0FF
    static let stringText = NSColor(srgbRed: 0.659, green: 0.820, blue: 0.553, alpha: 1.0)   // #A8D18D
    static let arrayText = NSColor(srgbRed: 0.824, green: 0.659, blue: 1.0, alpha: 1.0)      // #D2A8FF
    static let containerText = NSColor(srgbRed: 0.545, green: 0.580, blue: 0.620, alpha: 1.0)// #8B949E
    static let defaultText = NSColor(srgbRed: 0.882, green: 0.894, blue: 0.918, alpha: 1.0)  // #E1E4EA
    static let mutedText = NSColor(srgbRed: 0.545, green: 0.580, blue: 0.620, alpha: 1.0)    // #8B949E

    static func color(forBucket bucket: UInt8) -> NSColor {
        switch bucket {
        case 1:  return numberText
        case 2:  return stringText
        case 3:  return arrayText
        case 4:  return containerText
        default: return defaultText
        }
    }

    static let monoFont = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
    static let prefixFont = NSFont.systemFont(ofSize: 12.5, weight: .semibold)
}
