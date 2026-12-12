// Dicto für VS Code: startet `dicto lsp` – Fehler beim Tippen und Formatieren (Rechtsklick → Dokument formatieren).
"use strict";
const vscode = require("vscode");
const os = require("os");
const path = require("path");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function serverPath() {
  let p = vscode.workspace.getConfiguration("dicto").get("path") || "dicto";
  if (p.startsWith("~")) p = path.join(os.homedir(), p.slice(1));
  return p;
}

async function start(context) {
  if (!vscode.workspace.getConfiguration("dicto").get("languageServer")) return;
  const command = serverPath();
  client = new LanguageClient(
    "dicto",
    "Dicto",
    { command, args: ["lsp"] },
    { documentSelector: [{ language: "dicto" }] }
  );
  try {
    await client.start();
  } catch (err) {
    client = undefined;
    const de = vscode.env.language.startsWith("de");
    vscode.window.showWarningMessage(
      de
        ? `Dicto: \`${command} lsp\` ließ sich nicht starten. Ist Dicto installiert? Den Pfad stellst du unter „dicto.path“ ein.`
        : `Dicto: couldn't start \`${command} lsp\`. Is Dicto installed? You can set the path in "dicto.path".`
    );
  }
}

async function activate(context) {
  await start(context);
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration(async (e) => {
      if (!e.affectsConfiguration("dicto")) return;
      if (client) await client.stop();
      client = undefined;
      await start(context);
    })
  );
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
