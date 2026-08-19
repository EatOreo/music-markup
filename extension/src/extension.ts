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
  code code --install-extension muke-0.0.1.vsix
*/

export function activate(context: vscode.ExtensionContext) {
  const disposable = vscode.commands.registerCommand('muke.connectLSP', () => {
    connect_lsp();
  });
  context.subscriptions.push(disposable);
}

let client: LanguageClient;

function connect_lsp() {
  let serverOptions = () => {
    let socket = net.connect({
      port: 8053
    });
    let result: StreamInfo = {
      writer: socket,
      reader: socket
    };
    return Promise.resolve(result);
  };

  const outputChannel = vscode.window.createOutputChannel(
    "muke Language Server",
  );
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "muke" }], // here and in package.json activation event select the language we are providing features for
    progressOnInitialization: true,
    // synchronize: {           use this to monitor changes in other files, like when files depend on the contents of eachother
    //   configurationSection: "muke",
    //   fileEvents: vscode.workspace.createFileSystemWatcher("**/*.jso"),
    // },
    outputChannel: outputChannel,
  };
  client = new LanguageClient(
    "muke",
    "muke Language Server",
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