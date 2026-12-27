# Spec serveur — contrat futur, rien n'est implémenté

Phase finale ou projet séparé. Seuls existent `RemoteControlBackend` et `StreamingBackend` dans `src/core/remote_traits.rs`.
Prévu : HTTP/WebSocket, mDNS `_36musicpc._tcp.local`, appairage par jeton/QR, requêtes par plage, transcodage, OpenAPI.
Appui existant : `Command`, `PlayerState` et `Track` sont sérialisables, et les identifiants de la base sont stables.
