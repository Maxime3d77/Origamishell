// Evaluated in the current native top-level page, never injected at document
// start. Return only fixed status codes; no DOM text, URL or secret.
function(expectedOrigin, username, password, submit) {
  'use strict';
  try {
    if (window.top !== window || location.protocol !== 'https:' ||
        location.origin !== expectedOrigin || document.readyState === 'loading') return 'unavailable';
    const visible = field => {
      if (!(field instanceof HTMLInputElement) || !field.isConnected || field.disabled ||
          field.readOnly || field.closest('[hidden],[inert]') || !field.getClientRects().length) return false;
      const style = getComputedStyle(field);
      return style.visibility === 'visible' && style.display !== 'none';
    };
    const fields = Array.from(document.querySelectorAll('input'));
    const passwords = fields.filter(f => f.type === 'password' && !f.disabled);
    if (passwords.length !== 1 || !visible(passwords[0])) return 'no_form';
    const pass = passwords[0];
    if (pass.autocomplete.toLowerCase().includes('new-password') ||
        /(?:new|confirm|repeat|verify)[_-]?(?:password|pass|pwd)/i.test(pass.name+' '+pass.id)) return 'no_form';
    const form = pass.form;
    const users = fields.filter(f => visible(f) && ['text','email'].includes(f.type) &&
      f.form === form && (f.autocomplete.toLowerCase().split(/\s+/).includes('username') ||
      f.type === 'email' || /^(?:(?:login)?user(?:name|id)?|login(?:name|id)?|account|email)(?:input)?$/i.test(f.name.replace(/[-_]/g,'')) ||
      /^(?:(?:login)?user(?:name|id)?|login(?:name|id)?|account|email)(?:input)?$/i.test(f.id.replace(/[-_]/g,''))));
    if (users.length !== 1) return 'no_form';
    const user = users[0];
    const samePost = () => {
      if (!form) return false;
      const action = new URL(form.getAttribute('action') || location.href, document.baseURI);
      return action.protocol === 'https:' && action.origin === expectedOrigin &&
        !action.username && !action.password &&
        form.method.toLowerCase() === 'post' &&
        (!form.target || form.target.toLowerCase() === '_self');
    };
    // Never fill a form that explicitly submits a password via GET or to a
    // different origin; AJAX pages without a form may only be filled manually.
    const hasOverrides = () => form && Array.from(form.elements).some(control =>
      ['formaction','formmethod','formtarget'].some(name => control.hasAttribute(name)));
    if (form && (!samePost() || hasOverrides())) return 'unsafe_form';
    if ((user.value && user.value !== username) || pass.value ||
        (user.maxLength >= 0 && username.length > user.maxLength) ||
        (pass.maxLength >= 0 && password.length > pass.maxLength)) return 'occupied';
    const valueSetter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;
    valueSetter.call(user,username);
    valueSetter.call(pass,password);
    for (const field of [user,pass]) {
      field.dispatchEvent(new Event('input',{bubbles:true}));
      field.dispatchEvent(new Event('change',{bubbles:true}));
    }
    if (!submit) return 'filled';
    // No implicit submission for AJAX/nonstandard/MFA forms. A user can still
    // complete the native form manually; never retry automatically.
    if (!form || !samePost() || location.origin !== expectedOrigin ||
        !user.isConnected || !pass.isConnected || user.form !== form || pass.form !== form ||
        user.value !== username || pass.value !== password ||
        Array.from(document.querySelectorAll('input')).some(f => visible(f) && f.autocomplete.toLowerCase().includes('one-time-code')) ||
        hasOverrides() ||
        typeof HTMLFormElement.prototype.requestSubmit !== 'function') return 'filled';
    HTMLFormElement.prototype.requestSubmit.call(form);
    return 'submitted';
  } catch (_) {
    return 'unavailable';
  }
}
