import AppKit

func tagTypeName(_ t: UInt8) -> String {
    switch t {
    case 1:  return "TAG_BYTE"
    case 2:  return "TAG_SHORT"
    case 3:  return "TAG_INT"
    case 4:  return "TAG_LONG"
    case 5:  return "TAG_FLOAT"
    case 6:  return "TAG_DOUBLE"
    case 7:  return "TAG_BYTE_ARRAY"
    case 8:  return "TAG_STRING"
    case 9:  return "TAG_LIST"
    case 10: return "TAG_COMPOUND"
    case 11: return "TAG_INT_ARRAY"
    case 12: return "TAG_LONG_ARRAY"
    case 13: return "TAG_SHORT_ARRAY"
    default: return "TAG"
    }
}

enum Dialogs {
    static func showCreateTag(
        parent: NSWindow,
        ws: RustWorkspace,
        targetContainer: UInt64,
        tagType: UInt8,
        hasName: Bool
    ) -> (name: String?, value: String, listElementType: UInt8)? {
        let isScalar = (tagType >= 1 && tagType <= 6) || tagType == 8
        let isList = (tagType == 9)

        let alert = NSAlert()
        alert.messageText = "Add \(tagTypeName(tagType))"
        alert.informativeText = ""
        alert.addButton(withTitle: "Add")
        alert.addButton(withTitle: "Cancel")

        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 8
        stack.frame = NSRect(x: 0, y: 0, width: 320, height: 10)

        var nameField: NSTextField?
        if hasName {
            let lbl = NSTextField(labelWithString: "Name:")
            let tf = NSTextField(string: "")
            tf.placeholderString = "Tag name"
            tf.translatesAutoresizingMaskIntoConstraints = false
            tf.widthAnchor.constraint(equalToConstant: 320).isActive = true
            stack.addArrangedSubview(lbl)
            stack.addArrangedSubview(tf)
            nameField = tf
        }

        var valueField: NSTextField?
        if isScalar {
            let lbl = NSTextField(labelWithString: "Value:")
            let initial = (tagType == 5 || tagType == 6) ? "0.0" : (tagType == 8 ? "" : "0")
            let tf = NSTextField(string: initial)
            tf.font = Theme.monoFont
            tf.translatesAutoresizingMaskIntoConstraints = false
            tf.widthAnchor.constraint(equalToConstant: 320).isActive = true
            stack.addArrangedSubview(lbl)
            stack.addArrangedSubview(tf)
            valueField = tf
        }

        var listPopup: NSPopUpButton?
        let listTypes: [(String, UInt8)] = [
            ("Compound (TAG_COMPOUND)", 10),
            ("String (TAG_STRING)", 8),
            ("Int (TAG_INT)", 3),
            ("Double (TAG_DOUBLE)", 6),
            ("Float (TAG_FLOAT)", 5),
            ("Byte (TAG_BYTE)", 1),
            ("Short (TAG_SHORT)", 2),
            ("Long (TAG_LONG)", 4),
            ("Byte Array (TAG_BYTE_ARRAY)", 7),
            ("Int Array (TAG_INT_ARRAY)", 11),
            ("Long Array (TAG_LONG_ARRAY)", 12),
            ("List (TAG_LIST)", 9),
        ]
        if isList {
            let lbl = NSTextField(labelWithString: "Element Type:")
            let pop = NSPopUpButton()
            for (title, _) in listTypes {
                pop.addItem(withTitle: title)
            }
            pop.translatesAutoresizingMaskIntoConstraints = false
            pop.widthAnchor.constraint(equalToConstant: 320).isActive = true
            stack.addArrangedSubview(lbl)
            stack.addArrangedSubview(pop)
            listPopup = pop
        }

        stack.layoutSubtreeIfNeeded()
        stack.frame = NSRect(x: 0, y: 0, width: 320, height: stack.fittingSize.height)
        alert.accessoryView = stack
        alert.window.initialFirstResponder = nameField ?? valueField ?? listPopup

        while true {
            let response = alert.runModal()
            if response != .alertFirstButtonReturn {
                return nil
            }
            let n = nameField?.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
            if hasName {
                if !ws.validateTagName(containerId: targetContainer, currentName: nil, candidate: n ?? "") {
                    alert.informativeText = ws.lastError()
                    continue
                }
            }
            let val = valueField?.stringValue ?? ""
            if isScalar && !ws.validateScalarValue(tagType: tagType, input: val) {
                alert.informativeText = ws.lastError()
                continue
            }
            let elemIdx = listPopup?.indexOfSelectedItem ?? 0
            let elemType = (elemIdx >= 0 && elemIdx < listTypes.count) ? listTypes[elemIdx].1 : 10
            return (hasName ? n : nil, val, elemType)
        }
    }

    static func showRename(
        parent: NSWindow,
        ws: RustWorkspace,
        parentContainer: UInt64,
        currentName: String,
        allowEmpty: Bool
    ) -> String? {
        let alert = NSAlert()
        alert.messageText = "Rename Tag"
        alert.informativeText = ""
        alert.addButton(withTitle: "Rename")
        alert.addButton(withTitle: "Cancel")

        let tf = NSTextField(string: currentName)
        tf.frame = NSRect(x: 0, y: 0, width: 320, height: 24)
        alert.accessoryView = tf
        alert.window.initialFirstResponder = tf

        while true {
            let response = alert.runModal()
            if response != .alertFirstButtonReturn {
                return nil
            }
            let candidate = tf.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
            if !allowEmpty {
                if !ws.validateTagName(containerId: parentContainer, currentName: currentName, candidate: candidate) {
                    alert.informativeText = ws.lastError()
                    continue
                }
            }
            return candidate
        }
    }

    static func showEditArray(title: String, subtitle: String, initialData: String) -> String? {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = subtitle
        alert.addButton(withTitle: "Save")
        alert.addButton(withTitle: "Cancel")

        let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 460, height: 220))
        scroll.hasVerticalScroller = true
        scroll.borderType = .bezelBorder

        let textView = NSTextView(frame: NSRect(x: 0, y: 0, width: 445, height: 220))
        textView.font = Theme.monoFont
        textView.string = initialData
        textView.isAutomaticQuoteSubstitutionEnabled = false
        textView.isAutomaticDashSubstitutionEnabled = false
        textView.isRichText = false
        scroll.documentView = textView

        alert.accessoryView = scroll
        alert.window.initialFirstResponder = textView

        let response = alert.runModal()
        guard response == .alertFirstButtonReturn else { return nil }
        return textView.string
    }

    static func showAbout() {
        let alert = NSAlert()
        alert.icon = IconStore.shared.icon(named: "redstone-nbt-256.png", size: NSSize(width: 64, height: 64))
        alert.messageText = "Redstone NBT"
        alert.informativeText = "Version 2.0.0\n\nMinecraft NBT & World Editor for Java and Bedrock Edition.\nBased on Justin Aquadro's NBTExplorer.\nGNU GPLv3 — Copyright © 2026 Raul1x9"
        alert.addButton(withTitle: "OK")
        alert.runModal()
    }
}
