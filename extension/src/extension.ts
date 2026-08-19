import * as path from "path";
import * as vscode from "vscode";

import { ExtensionContext } from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
} from "vscode-languageclient/node";

let client: LanguageClient;

export function activate(context: ExtensionContext) {
  const isDebug = context.extensionMode === vscode.ExtensionMode.Development;
  const targetDir = path.resolve(
    __dirname,
    `../../language-server/target/${isDebug ? "debug" : "release"}`,
  );

  const serverExe = path.join(targetDir, "language-server");
  const serverOptions: ServerOptions = {
    run: { command: serverExe, transport: TransportKind.stdio },
    debug: { command: serverExe, transport: TransportKind.stdio },
  };

  const outputChannel = vscode.window.createOutputChannel(
    "muke language server",
  );
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "muke" }], // here and in package.json activation event select the language we are providing features for
    progressOnInitialization: true,
    // synchronize: {           use this to monitor changes in other files, like when files depend on the contents of eachother
    //   configurationSection: "lang",
    //   fileEvents: vscode.workspace.createFileSystemWatcher("**/*.jso"),
    // },
    outputChannel: outputChannel,
  };
  client = new LanguageClient(
    "muke",
    "muke language server",
    serverOptions,
    clientOptions,
  );

  client.start();
  outputChannel.show(true);
}

export function deactivate(): Thenable<void> | undefined {
  if (!client) {
    return undefined;
  }
  return client.stop();
}