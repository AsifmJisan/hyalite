# Hyalite Security Notes

Hyalite encryption protects file contents at rest and in transit when the encrypted
container is transferred without exposing its password/key.

It does not provide DRM. A browser that decrypts and renders an image necessarily
has access to the key and decoded visual data. A user controlling that browser
may extract the key or pixels.

Never embed a shared decryption key in public client-side JavaScript and describe
it as secret. For website access control, use per-user/per-session authorisation
and short-lived keys or server-controlled delivery, while recognising that
displayed pixels can still be captured.

Use established cryptographic libraries. Do not implement cryptographic primitives.
