"use strict";
var __createBinding = (this && this.__createBinding) || (Object.create ? (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    var desc = Object.getOwnPropertyDescriptor(m, k);
    if (!desc || ("get" in desc ? !m.__esModule : desc.writable || desc.configurable)) {
      desc = { enumerable: true, get: function() { return m[k]; } };
    }
    Object.defineProperty(o, k2, desc);
}) : (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    o[k2] = m[k];
}));
var __setModuleDefault = (this && this.__setModuleDefault) || (Object.create ? (function(o, v) {
    Object.defineProperty(o, "default", { enumerable: true, value: v });
}) : function(o, v) {
    o["default"] = v;
});
var __importStar = (this && this.__importStar) || (function () {
    var ownKeys = function(o) {
        ownKeys = Object.getOwnPropertyNames || function (o) {
            var ar = [];
            for (var k in o) if (Object.prototype.hasOwnProperty.call(o, k)) ar[ar.length] = k;
            return ar;
        };
        return ownKeys(o);
    };
    return function (mod) {
        if (mod && mod.__esModule) return mod;
        var result = {};
        if (mod != null) for (var k = ownKeys(mod), i = 0; i < k.length; i++) if (k[i] !== "default") __createBinding(result, mod, k[i]);
        __setModuleDefault(result, mod);
        return result;
    };
})();
Object.defineProperty(exports, "__esModule", { value: true });
exports.activate = activate;
exports.deactivate = deactivate;
const net = __importStar(require("net"));
const vscode = __importStar(require("vscode"));
const node_1 = require("vscode-languageclient/node");
/*
install:
  npm install -g @vscode/vsce (first time)
  vsce package
  code-insiders code --install-extension muma-0.0.1.vsix
*/
function activate(context) {
    connect_lsp();
}
let client;
function connect_lsp() {
    let serverOptions = () => {
        return new Promise((resolve, reject) => {
            const server = net.createServer((socket) => {
                server.close();
                const result = {
                    writer: socket,
                    reader: socket
                };
                resolve(result);
            });
            server.on('error', (err) => {
                reject(err);
            });
            server.listen(8053, 'localhost', () => {
                console.log('Waiting for language server to connect on port 8053...');
            });
        });
    };
    const outputChannel = vscode.window.createOutputChannel("music-markup language server");
    const clientOptions = {
        documentSelector: [{ scheme: "file", language: "muma" }], // here and in package.json activation event select the language we are providing features for
        progressOnInitialization: true,
        connectionOptions: { maxRestartCount: 20 },
        // synchronize: {           use this to monitor changes in other files, like when files depend on the contents of eachother
        //   configurationSection: "muma",
        //   fileEvents: vscode.workspace.createFileSystemWatcher("**/*.jso"),
        // },
        outputChannel: outputChannel,
    };
    client = new node_1.LanguageClient("muma", "music-markup language client", serverOptions, clientOptions);
    client.start();
}
function deactivate() {
    if (!client) {
        return undefined;
    }
    return client.stop();
}
//# sourceMappingURL=extension.js.map