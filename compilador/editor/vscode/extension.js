// Une VS Code con `nexo lsp`. No usa ningún paquete: habla el protocolo directamente, y las
// posiciones del editor y las del protocolo son las mismas.
'use strict';
const vscode = require('vscode');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const FILES = [{ language: 'nexo', scheme: 'file' }, { language: 'nexo', scheme: 'untitled' }];
let server = null;
let output, problems;

/** `nexo`: el del ajuste, el del PATH o el que deja `instalar.cmd`. Nunca el de la carpeta abierta. */
function find() {
    const set = vscode.workspace.getConfiguration('nexo').get('ruta', '').trim();
    if (set) return path.isAbsolute(set) && isFile(set) ? { file: set } : { error: `No encuentro el nexo del ajuste «nexo.ruta»: ${set}` };
    const name = process.platform === 'win32' ? 'nexo.exe' : 'nexo';
    const folders = (process.env.PATH || process.env.Path || '').split(path.delimiter).map((d) => d.replace(/^"|"$/g, '')).filter((d) => path.isAbsolute(d));
    if (process.env.LOCALAPPDATA) folders.push(path.join(process.env.LOCALAPPDATA, 'Programs', 'Nexo'));
    const file = folders.map((d) => path.join(d, name)).find(isFile);
    return file ? { file } : { error: 'No encuentro nexo. Instálalo, o escribe su ruta en el ajuste «nexo.ruta».' };
}
function isFile(f) { try { return fs.statSync(f).isFile(); } catch { return false; } }

function complain(text) {
    output.appendLine(text);
    vscode.window.showErrorMessage(`Nexo: ${text}`, 'Abrir ajustes').then((b) => { if (b) vscode.commands.executeCommand('workbench.action.openSettings', 'nexo.ruta'); });
}

class Server {
    constructor(file, retries) {
        this.file = file;
        this.retries = retries;
        this.waiting = new Map();
        this.last = 0;
        this.ready = false;
        this.queue = [];
        this.rest = Buffer.alloc(0);
        this.born = Date.now();
        output.appendLine(`Empieza ${file} lsp`);
        this.child = spawn(file, ['lsp'], { cwd: path.dirname(file), windowsHide: true });
        this.child.on('error', (e) => this.ended(`no se puede ejecutar ${file}: ${e.message}`));
        this.child.on('exit', (code) => this.ended(`se ha cerrado (código ${code})`, code));
        this.child.stdin.on('error', () => {});
        this.child.stderr.on('data', (b) => output.append(b.toString()));
        this.child.stdout.on('data', (b) => this.read(b));
        const completion = { completionItem: { snippetSupport: true } };
        this.ask('initialize', { processId: process.pid, rootUri: null, capabilities: { textDocument: { completion } } }, null, true).then((r) => {
            if (!r) return;
            this.ready = true;
            this.write({ method: 'initialized', params: {} });
            for (const m of this.queue.splice(0)) this.write(m);
            for (const d of vscode.workspace.textDocuments) this.open(d);
        });
    }
    ended(why, code) {
        if (server !== this) return;
        server = null;
        for (const f of this.waiting.values()) f(null);
        this.waiting.clear();
        problems.clear();
        if (code === 2 && !this.ready) return complain(`${this.file} es de una versión sin ayuda para editores. Hace falta la 0.3 o una posterior.`);
        output.appendLine(why);
        // Si aguantó un rato, es un fallo suelto; si no, se deja tras unos intentos.
        const retries = Date.now() - this.born > 60000 ? 3 : this.retries - 1;
        if (retries > 0 && code !== undefined) { server = new Server(this.file, retries); return; }
        complain(`La ayuda del editor ${why}. Para volver a probar: «Nexo: Reiniciar la ayuda del editor».`);
    }
    stop() {
        if (server === this) server = null;
        problems.clear();
        for (const f of this.waiting.values()) f(null);
        this.waiting.clear();
        const { child } = this;
        this.write({ id: ++this.last, method: 'shutdown', params: null });
        this.write({ method: 'exit' });
        child.stdin.end();
        setTimeout(() => child.kill(), 2000).unref();
    }
    write(m) {
        const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...m }));
        this.child.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
        this.child.stdin.write(body);
    }
    send(m, now) { if (this.ready || now) this.write(m); else this.queue.push(m); }
    /** La respuesta, o `null` si no la hay. */
    ask(method, params, cancel, now) {
        const id = ++this.last;
        return new Promise((done) => {
            this.waiting.set(id, done);
            this.send({ id, method, params }, now);
            if (cancel) cancel.onCancellationRequested(() => { if (this.waiting.has(id)) this.send({ method: '$/cancelRequest', params: { id } }); });
        });
    }
    read(bytes) {
        this.rest = Buffer.concat([this.rest, bytes]);
        for (;;) {
            const end = this.rest.indexOf('\r\n\r\n');
            if (end < 0) return;
            const size = Number(/content-length: *(\d+)/i.exec(this.rest.toString('latin1', 0, end))?.[1] ?? NaN);
            if (Number.isNaN(size)) { this.child.kill(); return; }
            if (this.rest.length < end + 4 + size) return;
            const m = JSON.parse(this.rest.toString('utf8', end + 4, end + 4 + size));
            this.rest = this.rest.subarray(end + 4 + size);
            if (m.method === 'textDocument/publishDiagnostics') show(m.params);
            else if (m.id != null && this.waiting.has(m.id)) {
                const done = this.waiting.get(m.id);
                this.waiting.delete(m.id);
                if (m.error && m.error.code !== -32800) output.appendLine(`Error ${m.error.code}: ${m.error.message}`);
                done(m.error ? null : m.result);
            }
        }
    }
    open(d) {
        if (!vscode.languages.match(FILES, d)) return;
        this.send({ method: 'textDocument/didOpen', params: { textDocument: { uri: d.uri.toString(), languageId: 'nexo', version: d.version, text: d.getText() } } });
    }
}

const range = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);
const words = (m) => (m ? new vscode.MarkdownString(m.value) : undefined);
const place = (d, p) => ({ textDocument: { uri: d.uri.toString() }, position: { line: p.line, character: p.character } });

function show(p) {
    const uri = vscode.Uri.parse(p.uri);
    problems.set(uri, p.diagnostics.map((d) => {
        const x = new vscode.Diagnostic(range(d.range), d.message, vscode.DiagnosticSeverity.Error);
        x.source = d.source;
        x.code = d.code;
        return x;
    }));
}

function start() {
    if (server) server.stop();
    const f = find();
    if (f.error) return complain(f.error);
    server = new Server(f.file, 3);
}

function activate(context) {
    output = vscode.window.createOutputChannel('Nexo');
    problems = vscode.languages.createDiagnosticCollection('nexo');
    const tell = (method, params) => { if (server && server.ready) server.send({ method, params }); };
    const ask = async (method, params, cancel) => (server ? server.ask(method, params, cancel) : null);
    const ours = (d) => vscode.languages.match(FILES, d) > 0;
    const watcher = vscode.workspace.createFileSystemWatcher('**/*.n');
    const touched = () => tell('workspace/didChangeWatchedFiles', { changes: [] });
    context.subscriptions.push(
        output, problems, watcher, watcher.onDidChange(touched), watcher.onDidCreate(touched), watcher.onDidDelete(touched),
        vscode.commands.registerCommand('nexo.reiniciar', start),
        vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('nexo.ruta')) start(); }),
        vscode.workspace.onDidOpenTextDocument((d) => { if (server && server.ready) server.open(d); }),
        vscode.workspace.onDidCloseTextDocument((d) => { if (ours(d)) tell('textDocument/didClose', { textDocument: { uri: d.uri.toString() } }); }),
        vscode.workspace.onDidSaveTextDocument((d) => { if (ours(d)) tell('textDocument/didSave', { textDocument: { uri: d.uri.toString() } }); }),
        vscode.workspace.onDidChangeTextDocument((e) => {
            if (ours(e.document) && e.contentChanges.length) tell('textDocument/didChange', { textDocument: { uri: e.document.uri.toString(), version: e.document.version }, contentChanges: [{ text: e.document.getText() }] });
        }),
        vscode.languages.registerHoverProvider(FILES, {
            async provideHover(d, p, cancel) {
                const r = await ask('textDocument/hover', place(d, p), cancel);
                return r && new vscode.Hover(words(r.contents), range(r.range));
            },
        }),
        vscode.languages.registerDefinitionProvider(FILES, {
            async provideDefinition(d, p, cancel) {
                const r = await ask('textDocument/definition', place(d, p), cancel);
                return r && new vscode.Location(vscode.Uri.parse(r.uri), range(r.range));
            },
        }),
        vscode.languages.registerCompletionItemProvider(FILES, {
            async provideCompletionItems(d, p, cancel) {
                const r = await ask('textDocument/completion', place(d, p), cancel);
                return r && r.map((i) => {
                    // El protocolo numera las clases desde 1, y VS Code, desde 0.
                    const x = new vscode.CompletionItem(i.label, i.kind - 1);
                    x.sortText = i.sortText;
                    x.filterText = i.filterText;
                    x.detail = i.detail;
                    x.documentation = words(i.documentation);
                    x.range = range(i.textEdit.range);
                    x.insertText = i.insertTextFormat === 2 ? new vscode.SnippetString(i.textEdit.newText) : i.textEdit.newText;
                    return x;
                });
            },
        }, '.', '@'),
        vscode.languages.registerDocumentFormattingEditProvider(FILES, {
            async provideDocumentFormattingEdits(d, _, cancel) {
                const r = await ask('textDocument/formatting', { textDocument: { uri: d.uri.toString() } }, cancel);
                return r && r.map((e) => vscode.TextEdit.replace(range(e.range), e.newText));
            },
        }),
    );
    start();
}

function deactivate() { if (server) server.stop(); }

module.exports = { activate, deactivate };
