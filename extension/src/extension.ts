import * as net from 'net';
import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  StreamInfo,
} from "vscode-languageclient/node";

/*
install:
  npm install -g @vscode/vsce (first time)
  vsce package
  code-insiders code --install-extension muma-0.0.1.vsix
*/

export function activate(context: vscode.ExtensionContext) {
  connect_lsp();
}

let client: LanguageClient;

function connect_lsp() {
  let serverOptions = () => {
    return new Promise<StreamInfo>((resolve, reject) => {
      const server = net.createServer((socket) => {
        server.close();

        const result: StreamInfo = {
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

  const outputChannel = vscode.window.createOutputChannel(
    "music-markup language server",
  );
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "muma" }], // here and in package.json activation event select the language we are providing features for
    progressOnInitialization: true,
    connectionOptions: { maxRestartCount: 20},
    // synchronize: {           use this to monitor changes in other files, like when files depend on the contents of eachother
    //   configurationSection: "muma",
    //   fileEvents: vscode.workspace.createFileSystemWatcher("**/*.jso"),
    // },
    outputChannel: outputChannel,
  };
  client = new LanguageClient(
    "muma",
    "music-markup language client",
    serverOptions,
    clientOptions,
  );

  client.start();
}

export function deactivate(): Thenable<void> | undefined {
  if (!client) {
    return undefined;
  }
  return client.stop();
}