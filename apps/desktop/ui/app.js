(function () {
  var tauri = window.__TAURI__;
  var form = document.getElementById("f");
  var input = document.getElementById("address");
  var err = document.getElementById("err");
  var go = document.getElementById("go");

  function show(msg) {
    err.textContent = msg;
    err.hidden = !msg;
  }

  if (tauri) {
    tauri.core.invoke("current_server").then(function (s) {
      if (s) input.value = s.replace(/\/$/, "");
    });
  }

  form.addEventListener("submit", function (e) {
    e.preventDefault();
    show("");
    if (!tauri) { show("Cet écran ne fonctionne que dans l'app PC."); return; }
    go.disabled = true;
    go.textContent = "Connexion…";
    tauri.core.invoke("connect", { address: input.value }).catch(function (m) {
      show(String(m));
      go.disabled = false;
      go.textContent = "Se connecter";
    });
  });
})();
