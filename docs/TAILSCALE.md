# Guía de configuración óptima de Tailscale para TailDesk

TailDesk funciona sobre LAN directa y sobre Tailscale sin servidores centrales. Para conseguir la mínima latencia posible (< 20 ms + RTT/2), conviene asegurar que Tailscale establece conexión **directa (P2P)** en lugar de pasar por un servidor relay **DERP**.

## 1. Instalación y MagicDNS
1. Instala Tailscale en ambos equipos con la misma cuenta (o comparte el equipo en la consola de Tailscale).
2. En el panel de administración de Tailscale (`DNS`), activa **MagicDNS**. Así podrás conectar escribiendo simplemente el nombre del equipo (p. ej. `pc-casa`).

## 2. Comprobar conexión directa
Ejecuta en PowerShell o terminal:
```powershell
tailscale ping <nombre-del-equipo>
```
- **Óptimo**: `pong from pc-casa (100.x.y.z) via 192.168.1.40:41641 in 2ms` o `via <IP-publica>:41641` (**direct**).
- **Relay (subóptimo)**: `via DERP(mad) in 45ms`.

## 3. Cómo salir de DERP y conseguir conexión directa
- Abre o reenvía el puerto **UDP 41641** en el router hacia el equipo host.
- Evita doble NAT o CGNAT si tu operador lo permite (o activa IPv6 si tu ISP ofrece IPv6 nativo).
- Desactiva otras VPNs simultáneas que intercepten el tráfico UDP de Tailscale.
- Desactiva **Exit Node** mientras usas TailDesk en red local o para conexiones directas.

## 4. Ejemplo de ACL en Tailscale (restringir puerto 47800)
```json
{
  "acls": [
    {
      "action": "accept",
      "src": ["autogroup:member"],
      "dst": ["autogroup:self:47800"]
    }
  ]
}
```

## 5. Wake-on-LAN remoto (opcional)
Si tienes un nodo Tailscale siempre encendido en la misma LAN que tu PC (por ejemplo una Raspberry Pi), puedes enviar el paquete mágico WoL desde ese nodo para despertar el PC antes de conectar con TailDesk.
