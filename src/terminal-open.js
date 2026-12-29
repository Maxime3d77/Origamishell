// Tauri closes the output channel when an invocation fails. The second
// invocation after first-use approval must register its own callback.
export async function openTerminal(request, { invoke, Channel, manualCredential, onOutput, isCurrent, confirm }) {
  const attempt = req => invoke('session_open', {
    request: req,
    manualCredential,
    output: new Channel(onOutput),
  });
  try {
    await attempt(request);
  } catch (error) {
    const match = request.allow_interactive && String(error).match(/^SSH_HOST_UNKNOWN:(SHA256:[A-Za-z0-9+/=]+)$/);
    if (!match || !request.host) throw error;
    if (!isCurrent()) return false;
    const { address, port } = request.host;
    const approved = confirm('Première connexion SSH à ' + address + ':' + port +
      '\n\nEmpreinte du serveur : ' + match[1] +
      '\n\nComparez cette empreinte avec celle communiquée par votre administrateur. N’acceptez que si elles correspondent.\n\nEnregistrer cette empreinte ?');
    if (!approved) throw Error('Empreinte SSH non approuvée. Connexion annulée.');
    if (!isCurrent()) return false;
    await attempt({ ...request, trusted_fingerprint: match[1] });
  }
  return true;
}
