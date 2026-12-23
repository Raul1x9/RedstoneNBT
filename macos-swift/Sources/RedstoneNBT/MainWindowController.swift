import AppKit

private let kPasteboardType = NSPasteboard.PasteboardType("io.github.raul1x9.redstonenbt.tag")

// MARK: - Drag & Drop Host View

final class DropHostView: NSView {
    var onFilesDropped: (([URL]) -> Void)?

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        registerForDraggedTypes([.fileURL])
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
        if sender.draggingPasteboard.canReadObject(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) {
            return .copy
        }
        return []
    }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        guard let urls = sender.draggingPasteboard.readObjects(
            forClasses: [NSURL.self],
            options: [.urlReadingFileURLsOnly: true]
        ) as? [URL], !urls.isEmpty else {
            return false
        }
        onFilesDropped?(urls)
        return true
    }
}

// MARK: - Inline-Editable Tree Cell

final class NbtCellView: NSTableCellView, NSTextFieldDelegate {
    let iconView = NSImageView()
    let prefixLabel = NSTextField(labelWithString: "")
    let valueField = NSTextField(string: "")

    var nodeId: UInt64 = 0
    var isScalar: Bool = false
    var originalValue: String = ""
    var onCommitScalar: ((UInt64, String) -> Bool)?

    private var prefixWidthConstraint: NSLayoutConstraint!

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        setupViews()
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    private func setupViews() {
        iconView.translatesAutoresizingMaskIntoConstraints = false
        iconView.imageScaling = .scaleProportionallyDown

        prefixLabel.translatesAutoresizingMaskIntoConstraints = false
        prefixLabel.font = Theme.prefixFont
        prefixLabel.textColor = Theme.prefixText
        prefixLabel.lineBreakMode = .byTruncatingTail
        prefixLabel.setContentHuggingPriority(.required, for: .horizontal)
        prefixLabel.setContentCompressionResistancePriority(.required, for: .horizontal)

        valueField.translatesAutoresizingMaskIntoConstraints = false
        valueField.font = Theme.monoFont
        valueField.isBordered = false
        valueField.drawsBackground = false
        valueField.isEditable = false
        valueField.isSelectable = false
        valueField.focusRingType = .none
        valueField.lineBreakMode = .byTruncatingTail
        valueField.delegate = self

        addSubview(iconView)
        addSubview(prefixLabel)
        addSubview(valueField)

        prefixWidthConstraint = prefixLabel.widthAnchor.constraint(greaterThanOrEqualToConstant: 0)

        NSLayoutConstraint.activate([
            iconView.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            iconView.centerYAnchor.constraint(equalTo: centerYAnchor),
            iconView.widthAnchor.constraint(equalToConstant: 16),
            iconView.heightAnchor.constraint(equalToConstant: 16),

            prefixLabel.leadingAnchor.constraint(equalTo: iconView.trailingAnchor, constant: 6),
            prefixLabel.centerYAnchor.constraint(equalTo: centerYAnchor),
            prefixWidthConstraint,

            valueField.leadingAnchor.constraint(equalTo: prefixLabel.trailingAnchor, constant: 0),
            valueField.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -6),
            valueField.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
    }

    func configure(view: NodeView) {
        self.nodeId = view.id
        self.isScalar = view.isScalar
        self.originalValue = view.valueDisplay

        iconView.image = IconStore.shared.icon(forNodeKind: view.kind)
        prefixLabel.stringValue = view.tagPrefix
        prefixLabel.isHidden = view.tagPrefix.isEmpty

        valueField.stringValue = view.valueDisplay
        valueField.textColor = Theme.color(forBucket: view.valueColor)
        valueField.isEditable = false
        valueField.isSelectable = false
        valueField.isBordered = false
        valueField.drawsBackground = false
    }

    func beginInlineEdit() {
        guard isScalar else { return }
        valueField.isEditable = true
        valueField.isSelectable = true
        valueField.isBordered = true
        valueField.drawsBackground = true
        valueField.backgroundColor = NSColor(srgbRed: 0.08, green: 0.085, blue: 0.095, alpha: 1.0)
        window?.makeFirstResponder(valueField)
        valueField.currentEditor()?.selectAll(nil)
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy commandSelector: Selector) -> Bool {
        if commandSelector == #selector(NSResponder.cancelOperation(_:)) {
            valueField.stringValue = originalValue
            endEditVisuals()
            window?.makeFirstResponder(superview?.superview)
            return true
        }
        return false
    }

    func controlTextDidEndEditing(_ obj: Notification) {
        let newText = valueField.stringValue
        endEditVisuals()
        if newText != originalValue {
            if let ok = onCommitScalar?(nodeId, newText), ok {
                originalValue = newText
            } else {
                valueField.stringValue = originalValue
            }
        }
    }

    private func endEditVisuals() {
        valueField.isEditable = false
        valueField.isSelectable = false
        valueField.isBordered = false
        valueField.drawsBackground = false
    }
}

// MARK: - Outline View Subclass for Enter / Delete / Single-Click Inline Edit

final class NbtOutlineView: NSOutlineView {
    var onReturnPressed: (() -> Void)?
    var onDeletePressed: (() -> Void)?
    var onValueClicked: ((Int) -> Void)?

    override func keyDown(with event: NSEvent) {
        // Return / Enter
        if event.keyCode == 36 || event.keyCode == 76 {
            onReturnPressed?()
            return
        }
        // Delete / Forward Delete
        if event.keyCode == 51 || event.keyCode == 117 {
            onDeletePressed?()
            return
        }
        super.keyDown(with: event)
    }

    override func mouseDown(with event: NSEvent) {
        let pt = convert(event.locationInWindow, from: nil)
        let row = self.row(at: pt)
        let wasSelected = (row >= 0 && selectedRow == row)
        super.mouseDown(with: event)

        if event.clickCount == 1 && row >= 0 && wasSelected {
            if let cell = view(atColumn: 0, row: row, makeIfNecessary: false) as? NbtCellView,
               cell.isScalar {
                let cellPt = cell.convert(event.locationInWindow, from: nil)
                if cellPt.x >= cell.valueField.frame.minX - 2 {
                    onValueClicked?(row)
                }
            }
        }
    }
}

// MARK: - Main Window Controller

final class MainWindowController: NSWindowController,
                                  NSWindowDelegate,
                                  NSOutlineViewDataSource,
                                  NSOutlineViewDelegate,
                                  NSTableViewDataSource,
                                  NSTableViewDelegate,
                                  NSMenuDelegate {
    let ws = RustWorkspace()

    private var rootHost: DropHostView!
    private var splitView: NSSplitView!
    private var leftPane: NSView!
    private var outlineScroll: NSScrollView!
    private var outlineView: NbtOutlineView!
    private var emptyCard: NSView!

    private var searchPanel: NSView!
    private var searchHeaderLabel: NSTextField!
    private var searchTable: NSTableView!
    private var searchField: NSSearchField!
    private var searchHits: [SearchHitItem] = []
    private var searchCursor: Int = -1

    private var statusLabel: NSTextField!
    private var formatLabel: NSTextField!

    // Toolbar buttons for live enable/disable
    private var btnSave: NSButton!
    private var btnRefresh: NSButton!
    private var btnCut: NSButton!
    private var btnCopy: NSButton!
    private var btnPaste: NSButton!
    private var btnRename: NSButton!
    private var btnEdit: NSButton!
    private var btnDelete: NSButton!
    private var tagButtons: [UInt8: NSButton] = [:]

    // Sort menu items for checkmark sync
    private var sortMenuItems: [UInt8: NSMenuItem] = [:]

    init() {
        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1100, height: 700),
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        win.title = "Redstone NBT"
        win.appearance = NSAppearance(named: .darkAqua)
        win.backgroundColor = Theme.windowBg
        win.minSize = NSSize(width: 760, height: 480)
        win.center()

        super.init(window: win)
        win.delegate = self

        setupUI()
        setupMenuBar()
        updateEmptyState()
        updateToolStates()
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    // MARK: - UI Setup

    private func setupUI() {
        guard let win = window else { return }
        rootHost = DropHostView(frame: win.contentLayoutRect)
        rootHost.wantsLayer = true
        rootHost.layer?.backgroundColor = Theme.windowBg.cgColor
        rootHost.onFilesDropped = { [weak self] urls in
            self?.handleDroppedURLs(urls)
        }
        win.contentView = rootHost

        // 1. Top Toolbar Strip
        let toolbarBar = NSView()
        toolbarBar.translatesAutoresizingMaskIntoConstraints = false
        toolbarBar.wantsLayer = true
        toolbarBar.layer?.backgroundColor = Theme.chromeBg.cgColor

        let toolbarStack = NSStackView()
        toolbarStack.translatesAutoresizingMaskIntoConstraints = false
        toolbarStack.orientation = .horizontal
        toolbarStack.alignment = .centerY
        toolbarStack.spacing = 2

        func makeBtn(icon: String, tip: String, action: Selector, tag: Int = 0) -> NSButton {
            let b = NSButton()
            b.translatesAutoresizingMaskIntoConstraints = false
            b.bezelStyle = .texturedRounded
            b.isBordered = false
            b.image = IconStore.shared.icon(named: icon)
            b.imagePosition = .imageOnly
            b.toolTip = tip
            b.tag = tag
            b.target = self
            b.action = action
            b.widthAnchor.constraint(equalToConstant: 26).isActive = true
            b.heightAnchor.constraint(equalToConstant: 26).isActive = true
            return b
        }

        func makeSep() -> NSView {
            let v = NSView()
            v.translatesAutoresizingMaskIntoConstraints = false
            v.wantsLayer = true
            v.layer?.backgroundColor = Theme.border.cgColor
            v.widthAnchor.constraint(equalToConstant: 1).isActive = true
            v.heightAnchor.constraint(equalToConstant: 18).isActive = true
            return v
        }

        toolbarStack.addArrangedSubview(makeBtn(icon: "document-24.png", tip: "New NBT File (⌘N)", action: #selector(onNewFile)))
        toolbarStack.addArrangedSubview(makeBtn(icon: "folder-open-document.png", tip: "Open File (⌘O)", action: #selector(onOpenFile)))
        toolbarStack.addArrangedSubview(makeBtn(icon: "folder-open.png", tip: "Open Folder (⇧⌘O)", action: #selector(onOpenFolder)))
        btnSave = makeBtn(icon: "disk.png", tip: "Save All (⌘S)", action: #selector(onSaveAll))
        btnRefresh = makeBtn(icon: "arrow-circle-double-135.png", tip: "Refresh (F5)", action: #selector(onRefresh))
        toolbarStack.addArrangedSubview(btnSave)
        toolbarStack.addArrangedSubview(btnRefresh)

        toolbarStack.addArrangedSubview(makeSep())
        btnCut = makeBtn(icon: "scissors.png", tip: "Cut (⌘X)", action: #selector(onCut))
        btnCopy = makeBtn(icon: "document-copy.png", tip: "Copy (⌘C)", action: #selector(onCopy))
        btnPaste = makeBtn(icon: "clipboard-paste.png", tip: "Paste (⌘V)", action: #selector(onPaste))
        toolbarStack.addArrangedSubview(btnCut)
        toolbarStack.addArrangedSubview(btnCopy)
        toolbarStack.addArrangedSubview(btnPaste)

        toolbarStack.addArrangedSubview(makeSep())
        btnRename = makeBtn(icon: "edit-replace.png", tip: "Rename (⌘R)", action: #selector(onRename))
        btnEdit = makeBtn(icon: "pencil.png", tip: "Edit Value (⌘E)", action: #selector(onEditValue))
        btnDelete = makeBtn(icon: "cross.png", tip: "Delete (⌫)", action: #selector(onDelete))
        toolbarStack.addArrangedSubview(btnRename)
        toolbarStack.addArrangedSubview(btnEdit)
        toolbarStack.addArrangedSubview(btnDelete)

        toolbarStack.addArrangedSubview(makeSep())
        let tagDefs: [(UInt8, String, String)] = [
            (1,  "document-attribute-b.png", "Add Byte Tag"),
            (2,  "document-attribute-s.png", "Add Short Tag"),
            (3,  "document-attribute-i.png", "Add Int Tag"),
            (4,  "document-attribute-l.png", "Add Long Tag"),
            (5,  "document-attribute-f.png", "Add Float Tag"),
            (6,  "document-attribute-d.png", "Add Double Tag"),
            (7,  "edit-code-b.png",          "Add Byte Array Tag"),
            (11, "edit-code-i.png",          "Add Int Array Tag"),
            (12, "edit-code-l.png",          "Add Long Array Tag"),
            (8,  "edit-small-caps.png",      "Add String Tag"),
            (9,  "edit-list.png",            "Add List Tag"),
            (10, "folder-open.png",          "Add Compound Tag"),
        ]
        for (t, icon, tip) in tagDefs {
            let b = makeBtn(icon: icon, tip: tip, action: #selector(onAddTagButton(_:)), tag: Int(t))
            tagButtons[t] = b
            toolbarStack.addArrangedSubview(b)
        }

        // Right-aligned compact Search
        searchField = NSSearchField()
        searchField.translatesAutoresizingMaskIntoConstraints = false
        searchField.placeholderString = "Search"
        searchField.target = self
        searchField.action = #selector(onRunSearch)
        searchField.sendsWholeSearchString = true
        searchField.widthAnchor.constraint(equalToConstant: 190).isActive = true

        let btnFindNext = makeBtn(icon: "binocular--arrow.png", tip: "Find Next (⌘G)", action: #selector(onFindNext))

        toolbarBar.addSubview(toolbarStack)
        toolbarBar.addSubview(searchField)
        toolbarBar.addSubview(btnFindNext)

        let topBorder = NSView()
        topBorder.translatesAutoresizingMaskIntoConstraints = false
        topBorder.wantsLayer = true
        topBorder.layer?.backgroundColor = Theme.border.cgColor
        toolbarBar.addSubview(topBorder)

        // 2. Main SplitView (Tree + On-Demand Search Results)
        splitView = NSSplitView()
        splitView.translatesAutoresizingMaskIntoConstraints = false
        splitView.isVertical = true
        splitView.dividerStyle = .thin

        leftPane = NSView()
        leftPane.wantsLayer = true
        leftPane.layer?.backgroundColor = Theme.treeBg.cgColor

        outlineView = NbtOutlineView()
        outlineView.backgroundColor = Theme.treeBg
        outlineView.rowHeight = 24
        outlineView.intercellSpacing = NSSize(width: 0, height: 0)
        outlineView.headerView = nil
        outlineView.indentationPerLevel = 18
        outlineView.dataSource = self
        outlineView.delegate = self
        outlineView.target = self
        outlineView.doubleAction = #selector(onOutlineDoubleClick)
        outlineView.onReturnPressed = { [weak self] in self?.onEditValue() }
        outlineView.onDeletePressed = { [weak self] in self?.onDelete() }
        outlineView.onValueClicked = { [weak self] row in
            guard let self = self else { return }
            if let cell = self.outlineView.view(atColumn: 0, row: row, makeIfNecessary: false) as? NbtCellView {
                cell.beginInlineEdit()
            }
        }

        let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("MainCol"))
        col.resizingMask = .autoresizingMask
        outlineView.addTableColumn(col)
        outlineView.outlineTableColumn = col

        let ctxMenu = NSMenu()
        ctxMenu.delegate = self
        outlineView.menu = ctxMenu

        outlineScroll = NSScrollView()
        outlineScroll.translatesAutoresizingMaskIntoConstraints = false
        outlineScroll.documentView = outlineView
        outlineScroll.hasVerticalScroller = true
        outlineScroll.hasHorizontalScroller = true
        outlineScroll.drawsBackground = true
        outlineScroll.backgroundColor = Theme.treeBg

        // Empty Drop Zone Card (clean & minimal)
        emptyCard = NSView()
        emptyCard.translatesAutoresizingMaskIntoConstraints = false
        emptyCard.wantsLayer = true
        emptyCard.layer?.backgroundColor = Theme.cardBg.cgColor
        emptyCard.layer?.cornerRadius = 10
        emptyCard.layer?.borderWidth = 1
        emptyCard.layer?.borderColor = Theme.border.cgColor

        let emptyStack = NSStackView()
        emptyStack.translatesAutoresizingMaskIntoConstraints = false
        emptyStack.orientation = .vertical
        emptyStack.alignment = .centerX
        emptyStack.spacing = 8

        let logoImg = NSImageView(image: IconStore.shared.icon(named: "redstone-nbt-256.png", size: NSSize(width: 48, height: 48)))
        let dropTitle = NSTextField(labelWithString: "Drop files or folders here")
        dropTitle.font = NSFont.systemFont(ofSize: 15, weight: .semibold)
        dropTitle.textColor = Theme.defaultText

        let dropHint = NSTextField(labelWithString: "Or use File → Open (⌘O) / New (⌘N)")
        dropHint.font = NSFont.systemFont(ofSize: 12)
        dropHint.textColor = Theme.mutedText

        emptyStack.addArrangedSubview(logoImg)
        emptyStack.addArrangedSubview(dropTitle)
        emptyStack.addArrangedSubview(dropHint)
        emptyCard.addSubview(emptyStack)

        leftPane.addSubview(outlineScroll)
        leftPane.addSubview(emptyCard)

        NSLayoutConstraint.activate([
            outlineScroll.leadingAnchor.constraint(equalTo: leftPane.leadingAnchor),
            outlineScroll.trailingAnchor.constraint(equalTo: leftPane.trailingAnchor),
            outlineScroll.topAnchor.constraint(equalTo: leftPane.topAnchor),
            outlineScroll.bottomAnchor.constraint(equalTo: leftPane.bottomAnchor),

            emptyCard.centerXAnchor.constraint(equalTo: leftPane.centerXAnchor),
            emptyCard.centerYAnchor.constraint(equalTo: leftPane.centerYAnchor),
            emptyCard.widthAnchor.constraint(greaterThanOrEqualToConstant: 320),

            emptyStack.leadingAnchor.constraint(equalTo: emptyCard.leadingAnchor, constant: 28),
            emptyStack.trailingAnchor.constraint(equalTo: emptyCard.trailingAnchor, constant: -28),
            emptyStack.topAnchor.constraint(equalTo: emptyCard.topAnchor, constant: 22),
            emptyStack.bottomAnchor.constraint(equalTo: emptyCard.bottomAnchor, constant: -22),
        ])

        // Right Search Results Panel
        searchPanel = NSView()
        searchPanel.wantsLayer = true
        searchPanel.layer?.backgroundColor = Theme.cardBg.cgColor
        searchPanel.isHidden = true

        searchHeaderLabel = NSTextField(labelWithString: "Search Results")
        searchHeaderLabel.translatesAutoresizingMaskIntoConstraints = false
        searchHeaderLabel.font = NSFont.systemFont(ofSize: 12, weight: .bold)
        searchHeaderLabel.textColor = Theme.prefixText

        let closeSearchBtn = NSButton(title: "✕", target: self, action: #selector(onCloseSearchResults))
        closeSearchBtn.translatesAutoresizingMaskIntoConstraints = false
        closeSearchBtn.isBordered = false
        closeSearchBtn.font = NSFont.systemFont(ofSize: 12)

        searchTable = NSTableView()
        searchTable.backgroundColor = .clear
        searchTable.headerView = nil
        searchTable.rowHeight = 38
        searchTable.dataSource = self
        searchTable.delegate = self
        let sCol = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("SearchCol"))
        sCol.resizingMask = .autoresizingMask
        searchTable.addTableColumn(sCol)

        let searchScroll = NSScrollView()
        searchScroll.translatesAutoresizingMaskIntoConstraints = false
        searchScroll.documentView = searchTable
        searchScroll.hasVerticalScroller = true
        searchScroll.drawsBackground = false

        searchPanel.addSubview(searchHeaderLabel)
        searchPanel.addSubview(closeSearchBtn)
        searchPanel.addSubview(searchScroll)

        NSLayoutConstraint.activate([
            searchHeaderLabel.leadingAnchor.constraint(equalTo: searchPanel.leadingAnchor, constant: 10),
            searchHeaderLabel.topAnchor.constraint(equalTo: searchPanel.topAnchor, constant: 8),

            closeSearchBtn.trailingAnchor.constraint(equalTo: searchPanel.trailingAnchor, constant: -8),
            closeSearchBtn.centerYAnchor.constraint(equalTo: searchHeaderLabel.centerYAnchor),

            searchScroll.leadingAnchor.constraint(equalTo: searchPanel.leadingAnchor),
            searchScroll.trailingAnchor.constraint(equalTo: searchPanel.trailingAnchor),
            searchScroll.topAnchor.constraint(equalTo: searchHeaderLabel.bottomAnchor, constant: 6),
            searchScroll.bottomAnchor.constraint(equalTo: searchPanel.bottomAnchor),
        ])

        splitView.addArrangedSubview(leftPane)
        splitView.addArrangedSubview(searchPanel)

        // 3. Clean Minimal Status Bar
        let statusBar = NSView()
        statusBar.translatesAutoresizingMaskIntoConstraints = false
        statusBar.wantsLayer = true
        statusBar.layer?.backgroundColor = Theme.chromeBg.cgColor

        let botBorder = NSView()
        botBorder.translatesAutoresizingMaskIntoConstraints = false
        botBorder.wantsLayer = true
        botBorder.layer?.backgroundColor = Theme.border.cgColor
        statusBar.addSubview(botBorder)

        statusLabel = NSTextField(labelWithString: "Ready")
        statusLabel.translatesAutoresizingMaskIntoConstraints = false
        statusLabel.font = NSFont.systemFont(ofSize: 11.5)
        statusLabel.textColor = Theme.mutedText

        formatLabel = NSTextField(labelWithString: "")
        formatLabel.translatesAutoresizingMaskIntoConstraints = false
        formatLabel.font = NSFont.systemFont(ofSize: 11.5)
        formatLabel.textColor = Theme.mutedText
        formatLabel.alignment = .right

        statusBar.addSubview(statusLabel)
        statusBar.addSubview(formatLabel)

        rootHost.addSubview(toolbarBar)
        rootHost.addSubview(splitView)
        rootHost.addSubview(statusBar)

        NSLayoutConstraint.activate([
            toolbarBar.leadingAnchor.constraint(equalTo: rootHost.leadingAnchor),
            toolbarBar.trailingAnchor.constraint(equalTo: rootHost.trailingAnchor),
            toolbarBar.topAnchor.constraint(equalTo: rootHost.topAnchor),
            toolbarBar.heightAnchor.constraint(equalToConstant: 36),

            toolbarStack.leadingAnchor.constraint(equalTo: toolbarBar.leadingAnchor, constant: 8),
            toolbarStack.centerYAnchor.constraint(equalTo: toolbarBar.centerYAnchor),

            btnFindNext.trailingAnchor.constraint(equalTo: toolbarBar.trailingAnchor, constant: -8),
            btnFindNext.centerYAnchor.constraint(equalTo: toolbarBar.centerYAnchor),

            searchField.trailingAnchor.constraint(equalTo: btnFindNext.leadingAnchor, constant: -4),
            searchField.centerYAnchor.constraint(equalTo: toolbarBar.centerYAnchor),

            topBorder.leadingAnchor.constraint(equalTo: toolbarBar.leadingAnchor),
            topBorder.trailingAnchor.constraint(equalTo: toolbarBar.trailingAnchor),
            topBorder.bottomAnchor.constraint(equalTo: toolbarBar.bottomAnchor),
            topBorder.heightAnchor.constraint(equalToConstant: 1),

            splitView.leadingAnchor.constraint(equalTo: rootHost.leadingAnchor),
            splitView.trailingAnchor.constraint(equalTo: rootHost.trailingAnchor),
            splitView.topAnchor.constraint(equalTo: toolbarBar.bottomAnchor),
            splitView.bottomAnchor.constraint(equalTo: statusBar.topAnchor),

            statusBar.leadingAnchor.constraint(equalTo: rootHost.leadingAnchor),
            statusBar.trailingAnchor.constraint(equalTo: rootHost.trailingAnchor),
            statusBar.bottomAnchor.constraint(equalTo: rootHost.bottomAnchor),
            statusBar.heightAnchor.constraint(equalToConstant: 24),

            botBorder.leadingAnchor.constraint(equalTo: statusBar.leadingAnchor),
            botBorder.trailingAnchor.constraint(equalTo: statusBar.trailingAnchor),
            botBorder.topAnchor.constraint(equalTo: statusBar.topAnchor),
            botBorder.heightAnchor.constraint(equalToConstant: 1),

            statusLabel.leadingAnchor.constraint(equalTo: statusBar.leadingAnchor, constant: 10),
            statusLabel.centerYAnchor.constraint(equalTo: statusBar.centerYAnchor),

            formatLabel.trailingAnchor.constraint(equalTo: statusBar.trailingAnchor, constant: -10),
            formatLabel.centerYAnchor.constraint(equalTo: statusBar.centerYAnchor),
        ])
    }

    // MARK: - Native macOS Menu Bar

    private func setupMenuBar() {
        let mainMenu = NSMenu()

        // App Menu
        let appItem = NSMenuItem()
        let appMenu = NSMenu(title: "Redstone NBT")
        appMenu.addItem(withTitle: "About Redstone NBT", action: #selector(onAbout), keyEquivalent: "").target = self
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide Redstone NBT", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(withTitle: "Quit Redstone NBT", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu
        mainMenu.addItem(appItem)

        // File Menu
        let fileItem = NSMenuItem()
        let fileMenu = NSMenu(title: "File")
        addItem(fileMenu, "New NBT File...", #selector(onNewFile), "n")
        addItem(fileMenu, "Open...", #selector(onOpenFile), "o")
        let openDir = addItem(fileMenu, "Open Folder...", #selector(onOpenFolder), "o")
        openDir.keyEquivalentModifierMask = [.command, .shift]
        addItem(fileMenu, "Open Minecraft Save Folder", #selector(onOpenMinecraftSaves), "")
        addItem(fileMenu, "Close Selected Root", #selector(onCloseRoot), "w")
        fileMenu.addItem(.separator())
        addItem(fileMenu, "Save All", #selector(onSaveAll), "s")
        let saveAs = addItem(fileMenu, "Save As...", #selector(onSaveAs), "s")
        saveAs.keyEquivalentModifierMask = [.command, .shift]
        let ref = addItem(fileMenu, "Refresh", #selector(onRefresh), "r")
        ref.keyEquivalentModifierMask = [.command, .shift]
        fileItem.submenu = fileMenu
        mainMenu.addItem(fileItem)

        // Edit Menu
        let editItem = NSMenuItem()
        let editMenu = NSMenu(title: "Edit")
        addItem(editMenu, "Cut", #selector(onCut), "x")
        addItem(editMenu, "Copy", #selector(onCopy), "c")
        addItem(editMenu, "Paste", #selector(onPaste), "v")
        editMenu.addItem(.separator())
        addItem(editMenu, "Rename", #selector(onRename), "r")
        addItem(editMenu, "Edit Value", #selector(onEditValue), "e")
        addItem(editMenu, "Delete", #selector(onDelete), String(Character(UnicodeScalar(NSBackspaceCharacter)!)))
        editMenu.addItem(.separator())
        addItem(editMenu, "Move Up", #selector(onMoveUp), String(Character(UnicodeScalar(NSUpArrowFunctionKey)!)))
        addItem(editMenu, "Move Down", #selector(onMoveDown), String(Character(UnicodeScalar(NSDownArrowFunctionKey)!)))
        editItem.submenu = editMenu
        mainMenu.addItem(editItem)

        // Search Menu
        let searchItem = NSMenuItem()
        let searchMenu = NSMenu(title: "Search")
        addItem(searchMenu, "Find...", #selector(onFocusSearch), "f")
        addItem(searchMenu, "Find Next", #selector(onFindNext), "g")
        searchItem.submenu = searchMenu
        mainMenu.addItem(searchItem)

        // View Menu
        let viewItem = NSMenuItem()
        let viewMenu = NSMenu(title: "View")
        let sortSubItem = NSMenuItem(title: "Sort Order", action: nil, keyEquivalent: "")
        let sortMenu = NSMenu(title: "Sort Order")
        let modes: [(String, UInt8)] = [
            ("Group Containers First (Default)", 0),
            ("Alphabetical (A to Z)", 1),
            ("By Tag Type", 2),
            ("File Order (Original)", 3),
        ]
        for (title, m) in modes {
            let mi = NSMenuItem(title: title, action: #selector(onSortMenuItem(_:)), keyEquivalent: "")
            mi.target = self
            mi.tag = Int(m)
            mi.state = (m == 0) ? .on : .off
            sortMenu.addItem(mi)
            sortMenuItems[m] = mi
        }
        sortSubItem.submenu = sortMenu
        viewMenu.addItem(sortSubItem)
        viewMenu.addItem(.separator())
        addItem(viewMenu, "Expand All", #selector(onExpandAll), "")
        addItem(viewMenu, "Collapse All", #selector(onCollapseAll), "")
        viewItem.submenu = viewMenu
        mainMenu.addItem(viewItem)

        NSApp.mainMenu = mainMenu
    }

    @discardableResult
    private func addItem(_ menu: NSMenu, _ title: String, _ action: Selector, _ key: String) -> NSMenuItem {
        let mi = NSMenuItem(title: title, action: action, keyEquivalent: key)
        mi.target = self
        menu.addItem(mi)
        return mi
    }

    // MARK: - Opening Paths

    func openPath(_ rawPath: String) {
        let clean = RustWorkspace.normalizeCliPath(rawPath)
        guard !clean.isEmpty else { return }
        let rootId = ws.openPath(clean)
        if rootId != 0 {
            reloadOutline()
            let item = ws.item(for: rootId)
            outlineView.expandItem(item)
            selectAndReveal(nodeId: rootId)
            statusLabel.stringValue = "Opened: \(URL(fileURLWithPath: clean).lastPathComponent)"
        } else {
            statusLabel.stringValue = "Error: \(ws.lastError())"
        }
        updateEmptyState()
        updateToolStates()
    }

    private func handleDroppedURLs(_ urls: [URL]) {
        var opened = 0
        var lastName = ""
        var lastRoot: UInt64 = 0
        for url in urls {
            let id = ws.openPath(url.path)
            if id != 0 {
                lastRoot = id
                lastName = url.lastPathComponent
                opened += 1
            }
        }
        if opened > 0 {
            reloadOutline()
            if lastRoot != 0 {
                outlineView.expandItem(ws.item(for: lastRoot))
                selectAndReveal(nodeId: lastRoot)
            }
            statusLabel.stringValue = (opened == 1) ? "Opened: \(lastName)" : "Opened \(opened) items."
            updateEmptyState()
            updateToolStates()
        }
    }

    // MARK: - Selection & State Helpers

    private func selectedNodeId() -> UInt64 {
        let row = outlineView.selectedRow
        guard row >= 0, let item = outlineView.item(atRow: row) as? OutlineItem else { return 0 }
        return item.nodeId
    }

    private func reloadOutline() {
        outlineView.reloadData()
    }

    private func selectAndReveal(nodeId: UInt64) {
        guard nodeId != 0 else { return }
        var chain: [UInt64] = []
        var cur = nodeId
        while cur != 0 {
            chain.append(cur)
            cur = ws.parent(of: cur)
        }
        chain.reverse()
        for i in 0..<(max(0, chain.count - 1)) {
            _ = ws.expandNode(chain[i])
            outlineView.expandItem(ws.item(for: chain[i]))
        }
        let targetRow = outlineView.row(forItem: ws.item(for: nodeId))
        if targetRow >= 0 {
            outlineView.selectRowIndexes(IndexSet(integer: targetRow), byExtendingSelection: false)
            outlineView.scrollRowToVisible(targetRow)
        }
    }

    private func updateEmptyState() {
        let empty = ws.roots().isEmpty
        emptyCard.isHidden = !empty
        outlineScroll.isHidden = empty
    }

    private func updateToolStates() {
        syncFromPasteboard()
        let sel = selectedNodeId()
        let caps = ws.capabilities(selectedId: sel)

        func applyBtn(_ b: NSButton, _ enabled: Bool) {
            b.isEnabled = enabled
            b.alphaValue = enabled ? 1.0 : 0.28
        }

        applyBtn(btnSave, ws.hasUnsavedChanges())
        applyBtn(btnRefresh, caps.can_refresh)
        applyBtn(btnCut, caps.can_cut)
        applyBtn(btnCopy, caps.can_copy)
        applyBtn(btnPaste, caps.can_paste)
        applyBtn(btnRename, caps.can_rename)
        applyBtn(btnEdit, caps.can_edit_value)
        applyBtn(btnDelete, caps.can_delete)

        for (t, b) in tagButtons {
            let enabled = (caps.can_add_mask & (1 << UInt16(t))) != 0
            applyBtn(b, enabled)
        }

        formatLabel.stringValue = (sel != 0) ? ws.nodeFormatSummary(sel) : ""
    }

    private func syncFromPasteboard() {
        if let data = NSPasteboard.general.data(forType: kPasteboardType), !data.isEmpty {
            _ = ws.setClipboardBytes(data)
        }
    }

    private func writeToPasteboard(_ data: Data) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setData(data, forType: kPasteboardType)
    }

    // MARK: - Actions

    @objc private func onNewFile() {
        let panel = NSSavePanel()
        panel.title = "Create New NBT File"
        panel.nameFieldStringValue = "new.nbt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let comp: UInt8 = url.pathExtension.lowercased() == "dat" ? 1 : 0
        let rootId = ws.createNewNbtFile(path: url.path, compressionId: comp)
        if rootId != 0 {
            reloadOutline()
            selectAndReveal(nodeId: rootId)
            updateEmptyState()
            updateToolStates()
            statusLabel.stringValue = "Created: \(url.lastPathComponent)"
        } else {
            statusLabel.stringValue = "Error: \(ws.lastError())"
        }
    }

    @objc private func onOpenFile() {
        let panel = NSOpenPanel()
        panel.title = "Open NBT or Region File"
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = true
        guard panel.runModal() == .OK else { return }
        handleDroppedURLs(panel.urls)
    }

    @objc private func onOpenFolder() {
        let panel = NSOpenPanel()
        panel.title = "Open Folder / World"
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        openPath(url.path)
    }

    @objc private func onOpenMinecraftSaves() {
        let dir = RustWorkspace.defaultMinecraftSavesDir()
        if !dir.isEmpty && FileManager.default.fileExists(atPath: dir) {
            openPath(dir)
        } else {
            onOpenFolder()
        }
    }

    @objc private func onCloseRoot() {
        let sel = selectedNodeId()
        guard sel != 0, ws.parent(of: sel) == 0 else { return }
        if let v = ws.nodeView(of: sel), v.isModified {
            let alert = NSAlert()
            alert.messageText = "Unsaved Changes"
            alert.informativeText = "Close '\(v.fullDisplay)' without saving?"
            alert.addButton(withTitle: "Close Without Saving")
            alert.addButton(withTitle: "Cancel")
            if alert.runModal() != .alertFirstButtonReturn { return }
        }
        if ws.closeRoot(sel) {
            reloadOutline()
            updateEmptyState()
            updateToolStates()
            statusLabel.stringValue = "Closed root."
        }
    }

    @objc private func onSaveAll() {
        let saved = ws.saveAll()
        if saved >= 0 {
            reloadOutline()
            updateToolStates()
            statusLabel.stringValue = saved > 0 ? "Saved \(saved) modified item(s)." : "No modifications to save."
        } else {
            let alert = NSAlert()
            alert.messageText = "Save Failed"
            alert.informativeText = ws.lastError()
            alert.runModal()
        }
    }

    @objc private func onSaveAs() {
        var target = selectedNodeId()
        if target == 0, let first = ws.roots().first { target = first }
        guard target != 0 else { return }

        let panel = NSSavePanel()
        panel.title = "Save NBT File As"
        panel.nameFieldStringValue = "export.nbt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let comp: UInt8 = url.pathExtension.lowercased() == "dat" ? 1 : 0
        let fid = ws.saveAs(nodeId: target, newPath: url.path, compressionId: comp)
        if fid != 0 {
            reloadOutline()
            updateToolStates()
            statusLabel.stringValue = "Saved as: \(url.lastPathComponent)"
        } else {
            statusLabel.stringValue = "Save As failed: \(ws.lastError())"
        }
    }

    @objc private func onRefresh() {
        let sel = selectedNodeId()
        if sel != 0 {
            let refId = ws.refreshNode(sel)
            reloadOutline()
            if refId != 0 { selectAndReveal(nodeId: refId) }
            statusLabel.stringValue = "Refreshed."
        } else {
            for r in ws.roots() { _ = ws.refreshNode(r) }
            reloadOutline()
            statusLabel.stringValue = "Refreshed all."
        }
        updateToolStates()
    }

    @objc private func onCut() {
        let sel = selectedNodeId()
        guard sel != 0, let bytes = ws.cutNode(sel) else { return }
        writeToPasteboard(bytes)
        reloadOutline()
        updateToolStates()
        statusLabel.stringValue = "Cut tag."
    }

    @objc private func onCopy() {
        let sel = selectedNodeId()
        guard sel != 0, let bytes = ws.copyNode(sel) else { return }
        writeToPasteboard(bytes)
        updateToolStates()
        statusLabel.stringValue = "Copied tag."
    }

    @objc private func onPaste() {
        syncFromPasteboard()
        let newId = ws.pasteInto(selectedId: selectedNodeId())
        if newId != 0 {
            reloadOutline()
            selectAndReveal(nodeId: newId)
            updateToolStates()
            statusLabel.stringValue = "Pasted tag."
        } else {
            statusLabel.stringValue = ws.lastError()
        }
    }

    @objc private func onRename() {
        guard let win = window else { return }
        let sel = selectedNodeId()
        guard sel != 0, let view = ws.nodeView(of: sel) else { return }
        let isFileRoot = (view.kind == 1)
        let parentId = ws.parent(of: sel)
        let curName = ws.nodeTagName(sel)
        if let newName = Dialogs.showRename(parent: win, ws: ws, parentContainer: parentId, currentName: curName, allowEmpty: isFileRoot) {
            if ws.renameNode(sel, newName: newName) {
                reloadOutline()
                selectAndReveal(nodeId: sel)
                updateToolStates()
                statusLabel.stringValue = "Renamed to '\(newName)'."
            } else {
                statusLabel.stringValue = ws.lastError()
            }
        }
    }

    @objc private func onEditValue() {
        let row = outlineView.selectedRow
        let sel = selectedNodeId()
        guard row >= 0, sel != 0, let view = ws.nodeView(of: sel) else { return }

        if view.isScalar {
            if let cell = outlineView.view(atColumn: 0, row: row, makeIfNecessary: false) as? NbtCellView {
                cell.beginInlineEdit()
            }
            return
        }
        if view.isContainer {
            let item = ws.item(for: sel)
            if outlineView.isItemExpanded(item) {
                outlineView.collapseItem(item)
            } else {
                outlineView.expandItem(item)
            }
            return
        }
        if view.isArray, let dataStr = ws.arrayEditString(nodeId: sel) {
            let tagName = ws.nodeTagName(sel)
            let subtitle: String
            switch view.kind {
            case 17: subtitle = "Byte Array (-128 to 255 or 0x00 hex, comma/space separated)"
            case 21: subtitle = "Int Array (32-bit integers, comma/space separated)"
            case 22: subtitle = "Long Array (64-bit integers, comma/space separated)"
            default: subtitle = "Array values (comma/space separated)"
            }
            if let edited = Dialogs.showEditArray(title: "Edit \(tagName.isEmpty ? "Array" : tagName)", subtitle: subtitle, initialData: dataStr) {
                let res = ws.editArray(nodeId: sel, text: edited)
                if res > 0 {
                    reloadOutline()
                    selectAndReveal(nodeId: sel)
                    updateToolStates()
                    statusLabel.stringValue = "Updated array."
                } else if res < 0 {
                    statusLabel.stringValue = ws.lastError()
                }
            }
        }
    }

    @objc private func onDelete() {
        let sel = selectedNodeId()
        guard sel != 0 else { return }
        if ws.deleteNode(sel) {
            reloadOutline()
            updateToolStates()
            statusLabel.stringValue = "Deleted."
        } else {
            statusLabel.stringValue = ws.lastError()
        }
    }

    @objc private func onMoveUp() {
        let sel = selectedNodeId()
        guard sel != 0 else { return }
        if ws.moveListItem(sel, delta: -1) {
            reloadOutline()
            selectAndReveal(nodeId: sel)
            updateToolStates()
        }
    }

    @objc private func onMoveDown() {
        let sel = selectedNodeId()
        guard sel != 0 else { return }
        if ws.moveListItem(sel, delta: 1) {
            reloadOutline()
            selectAndReveal(nodeId: sel)
            updateToolStates()
        }
    }

    @objc private func onAddTagButton(_ sender: AnyObject) {
        let t = UInt8(sender.tag)
        addTag(tagType: t)
    }

    private func addTag(tagType: UInt8) {
        guard let win = window else { return }
        let target = ws.targetContainerForNewTag(selectedId: selectedNodeId(), tagType: tagType)
        guard target != 0 else {
            statusLabel.stringValue = "Select a compatible container first."
            return
        }
        let hasName = ws.containerRequiresName(target)
        if let res = Dialogs.showCreateTag(parent: win, ws: ws, targetContainer: target, tagType: tagType, hasName: hasName) {
            let newId = ws.createTagFromInputs(
                targetContainer: target,
                tagType: tagType,
                name: res.name,
                initialValue: res.value,
                listElemType: res.listElementType
            )
            if newId != 0 {
                reloadOutline()
                selectAndReveal(nodeId: newId)
                updateToolStates()
                statusLabel.stringValue = "Added \(tagTypeName(tagType))."
            } else {
                statusLabel.stringValue = ws.lastError()
            }
        }
    }

    // MARK: - Search

    @objc private func onFocusSearch() {
        window?.makeFirstResponder(searchField)
    }

    @objc private func onRunSearch() {
        let q = searchField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return }
        searchHits = ws.search(query: q, maxResults: 2000)
        searchCursor = -1
        searchHeaderLabel.stringValue = "Search Results (\(searchHits.count))"
        searchTable.reloadData()
        searchPanel.isHidden = searchHits.isEmpty
        if !searchHits.isEmpty {
            splitView.setPosition(max(450, splitView.bounds.width - 300), ofDividerAt: 0)
            onFindNext()
        }
        statusLabel.stringValue = "Found \(searchHits.count) match(es)."
    }

    @objc private func onFindNext() {
        if searchHits.isEmpty {
            if !searchField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                onRunSearch()
            }
            return
        }
        searchCursor = (searchCursor + 1) % searchHits.count
        searchTable.selectRowIndexes(IndexSet(integer: searchCursor), byExtendingSelection: false)
        searchTable.scrollRowToVisible(searchCursor)
        jumpToSearchRow(searchCursor)
    }

    @objc private func onCloseSearchResults() {
        searchPanel.isHidden = true
    }

    private func jumpToSearchRow(_ row: Int) {
        guard row >= 0 && row < searchHits.count else { return }
        let nodeId = ws.navigateSearchHit(searchHits[row].index)
        if nodeId != 0 {
            reloadOutline()
            selectAndReveal(nodeId: nodeId)
            updateToolStates()
        }
    }

    // MARK: - View

    @objc private func onSortMenuItem(_ sender: NSMenuItem) {
        let mode = UInt8(sender.tag)
        ws.setSortMode(mode)
        for (m, item) in sortMenuItems {
            item.state = (m == mode) ? .on : .off
        }
        reloadOutline()
    }

    @objc private func onExpandAll() {
        let sel = selectedNodeId()
        _ = ws.expandAll(targetId: sel, maxDepth: 5)
        reloadOutline()
        if sel != 0 {
            outlineView.expandItem(ws.item(for: sel), expandChildren: true)
        } else {
            for r in ws.roots() {
                outlineView.expandItem(ws.item(for: r), expandChildren: true)
            }
        }
    }

    @objc private func onCollapseAll() {
        let sel = selectedNodeId()
        if sel != 0 {
            outlineView.collapseItem(ws.item(for: sel), collapseChildren: true)
        } else {
            outlineView.collapseItem(nil, collapseChildren: true)
        }
        _ = ws.collapseAll(targetId: sel)
        reloadOutline()
    }

    @objc private func onAbout() {
        Dialogs.showAbout()
    }

    @objc private func onOutlineDoubleClick() {
        onEditValue()
    }

    // MARK: - Window Close Guard

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        return confirmCloseIfUnsaved()
    }

    func confirmCloseIfUnsaved() -> Bool {
        guard ws.hasUnsavedChanges() else { return true }
        let alert = NSAlert()
        alert.messageText = "Unsaved Changes"
        alert.informativeText = "Do you want to save your changes before closing?"
        alert.addButton(withTitle: "Save")
        alert.addButton(withTitle: "Don't Save")
        alert.addButton(withTitle: "Cancel")
        let res = alert.runModal()
        if res == .alertThirdButtonReturn { return false }
        if res == .alertFirstButtonReturn {
            onSaveAll()
            return !ws.hasUnsavedChanges()
        }
        return true
    }

    // MARK: - NSOutlineViewDataSource

    func outlineView(_ outlineView: NSOutlineView, numberOfChildrenOfItem item: Any?) -> Int {
        if let oi = item as? OutlineItem {
            return ws.children(of: oi.nodeId).count
        }
        return ws.roots().count
    }

    func outlineView(_ outlineView: NSOutlineView, child index: Int, ofItem item: Any?) -> Any {
        let ids = (item as? OutlineItem).map { ws.children(of: $0.nodeId) } ?? ws.roots()
        return ws.item(for: ids[index])
    }

    func outlineView(_ outlineView: NSOutlineView, isItemExpandable item: Any) -> Bool {
        guard let oi = item as? OutlineItem, let v = ws.nodeView(of: oi.nodeId) else { return false }
        return v.hasChildrenOrExpandable
    }

    // MARK: - NSOutlineViewDelegate

    func outlineViewItemWillExpand(_ notification: Notification) {
        if let oi = notification.userInfo?["NSObject"] as? OutlineItem {
            if !ws.expandNode(oi.nodeId) {
                statusLabel.stringValue = "Error: \(ws.lastError())"
            }
        }
    }

    func outlineViewItemDidCollapse(_ notification: Notification) {
        if let oi = notification.userInfo?["NSObject"] as? OutlineItem {
            _ = ws.collapseNode(oi.nodeId)
        }
    }

    func outlineViewSelectionDidChange(_ notification: Notification) {
        updateToolStates()
    }

    func outlineView(_ outlineView: NSOutlineView, viewFor tableColumn: NSTableColumn?, item: Any) -> NSView? {
        guard let oi = item as? OutlineItem, let v = ws.nodeView(of: oi.nodeId) else { return nil }
        let id = NSUserInterfaceItemIdentifier("NbtCell")
        let cell = (outlineView.makeView(withIdentifier: id, owner: self) as? NbtCellView) ?? {
            let c = NbtCellView(frame: NSRect(x: 0, y: 0, width: 400, height: 24))
            c.identifier = id
            return c
        }()
        cell.configure(view: v)
        cell.onCommitScalar = { [weak self] nodeId, text in
            guard let self = self else { return false }
            let res = self.ws.editScalar(nodeId: nodeId, text: text)
            if res >= 0 {
                if res > 0 {
                    self.updateToolStates()
                    self.statusLabel.stringValue = "Updated value."
                }
                return true
            } else {
                self.statusLabel.stringValue = "Error: \(self.ws.lastError())"
                return false
            }
        }
        return cell
    }

    // MARK: - Context Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        let clickedRow = outlineView.clickedRow
        if clickedRow >= 0 {
            outlineView.selectRowIndexes(IndexSet(integer: clickedRow), byExtendingSelection: false)
        }
        updateToolStates()
        let sel = selectedNodeId()
        let caps = ws.capabilities(selectedId: sel)

        func add(_ title: String, _ action: Selector, _ enabled: Bool) {
            let mi = NSMenuItem(title: title, action: enabled ? action : nil, keyEquivalent: "")
            mi.target = self
            mi.isEnabled = enabled
            menu.addItem(mi)
        }

        add("Edit Value", #selector(onEditValue), caps.can_edit_value)
        add("Rename", #selector(onRename), caps.can_rename)
        add("Delete", #selector(onDelete), caps.can_delete)
        menu.addItem(.separator())
        add("Cut", #selector(onCut), caps.can_cut)
        add("Copy", #selector(onCopy), caps.can_copy)
        add("Paste", #selector(onPaste), caps.can_paste)
        menu.addItem(.separator())
        add("Move Up", #selector(onMoveUp), caps.can_move_up)
        add("Move Down", #selector(onMoveDown), caps.can_move_down)
        menu.addItem(.separator())

        let addSub = NSMenuItem(title: "Add Tag", action: nil, keyEquivalent: "")
        let sub = NSMenu()
        let types: [(UInt8, String)] = [
            (1, "Byte"), (2, "Short"), (3, "Int"), (4, "Long"),
            (5, "Float"), (6, "Double"), (7, "Byte Array"),
            (11, "Int Array"), (12, "Long Array"), (8, "String"),
            (9, "List"), (10, "Compound"),
        ]
        for (t, label) in types {
            let enabled = (caps.can_add_mask & (1 << UInt16(t))) != 0
            let mi = NSMenuItem(title: label, action: enabled ? #selector(onAddTagButton(_:)) : nil, keyEquivalent: "")
            mi.target = self
            mi.tag = Int(t)
            mi.isEnabled = enabled
            sub.addItem(mi)
        }
        addSub.submenu = sub
        menu.addItem(addSub)

        if sel != 0 && ws.parent(of: sel) == 0 {
            menu.addItem(.separator())
            add("Close Root", #selector(onCloseRoot), true)
        }
    }

    // MARK: - Search Results Table

    func numberOfRows(in tableView: NSTableView) -> Int {
        return searchHits.count
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        guard row >= 0 && row < searchHits.count else { return nil }
        let hit = searchHits[row]
        let cell = NSTableCellView()
        let top = NSTextField(labelWithString: hit.matchText)
        top.translatesAutoresizingMaskIntoConstraints = false
        top.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
        top.textColor = Theme.numberText
        top.lineBreakMode = .byTruncatingTail

        let sub = NSTextField(labelWithString: hit.displayPath)
        sub.translatesAutoresizingMaskIntoConstraints = false
        sub.font = NSFont.systemFont(ofSize: 10.5)
        sub.textColor = Theme.mutedText
        sub.lineBreakMode = .byTruncatingHead

        cell.addSubview(top)
        cell.addSubview(sub)
        NSLayoutConstraint.activate([
            top.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 6),
            top.trailingAnchor.constraint(equalTo: cell.trailingAnchor, constant: -6),
            top.topAnchor.constraint(equalTo: cell.topAnchor, constant: 3),

            sub.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 6),
            sub.trailingAnchor.constraint(equalTo: cell.trailingAnchor, constant: -6),
            sub.topAnchor.constraint(equalTo: top.bottomAnchor, constant: 1),
        ])
        return cell
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        let row = searchTable.selectedRow
        if row >= 0 {
            searchCursor = row
            jumpToSearchRow(row)
        }
    }
}
