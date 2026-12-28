# Lee la app anterior del salón. Solo hace consultas: nunca escribe en su base.
# La conexión la da el propio programa anterior, así que aquí no hay ninguna clave.
$ErrorActionPreference = 'Stop'
try {
  $dirs = @(Get-CimInstance Win32_Process -Filter "Name='VentasStock.exe'" | Where-Object ExecutablePath | ForEach-Object { Split-Path $_.ExecutablePath })
  $shell = New-Object -ComObject WScript.Shell
  foreach ($d in 'Desktop', 'CommonDesktopDirectory') {
    $dirs += @(Get-ChildItem ([Environment]::GetFolderPath($d)) -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object { $shell.CreateShortcut($_.FullName).TargetPath } | Where-Object { $_ -like '*\VentasStock.exe' } | ForEach-Object { Split-Path $_ })
  }
  $dirs += @(Get-ChildItem 'C:\' -Directory -Filter 'VentasStock*' -ErrorAction SilentlyContinue | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Recurse -Filter VentasStock_BLL.exe -ErrorAction SilentlyContinue } | ForEach-Object DirectoryName)
  $dll = $dirs | ForEach-Object { Join-Path $_ 'VentasStock_BLL.exe' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
  if (-not $dll) { throw 'No encuentro la app anterior en este equipo' }

  $app = [Reflection.Assembly]::UnsafeLoadFrom($dll)
  $row = @($app.CreateInstance('VentasStock_BLL.BLL_SV_Login').TraeCaptasoft())[0]
  if ($row -is [Data.DataTable]) { $row = $row.Rows[0] }
  if (-not $row) { throw 'La app anterior está, pero no se pudo abrir su base de datos' }
  $connection = $app.CreateInstance('VentasStock_BLL.ClaseEncripta').Desencriptar([string]$row.captasoft)
  $engine = [AppDomain]::CurrentDomain.GetAssemblies() | Where-Object { $_.GetName().Name -eq 'System.Data.SqlServerCe' } | Select-Object -First 1
  $db = $engine.CreateInstance('System.Data.SqlServerCe.SqlCeConnection')
  $db.ConnectionString = $connection
  $db.Open()

  function Rows($sql) {
    $cmd = $db.CreateCommand(); $cmd.CommandText = $sql
    $r = $cmd.ExecuteReader()
    while ($r.Read()) {
      $o = [ordered]@{}
      for ($i = 0; $i -lt $r.FieldCount; $i++) {
        $v = $r.GetValue($i)
        if ($v -is [DBNull]) { $v = $null } elseif ($v -is [DateTime]) { $v = $v.ToString('yyyy-MM-ddTHH:mm:ss') } elseif ($v -is [string]) { $v = $v.Trim() }
        $o[$r.GetName($i)] = $v
      }
      [pscustomobject]$o
    }
    $r.Close()
  }

  $caja = @(Rows 'SELECT Estado, FechaEstado, FondoCaja FROM CajaEstado WHERE NumeroCaja = 1')
  $since = if ($caja.Count -and $caja[0].FechaEstado) { $caja[0].FechaEstado.Replace('T', ' ') } else { '9999-12-31 00:00:00' }
  $out = [ordered]@{
    carpeta     = Split-Path $dll
    caja        = $caja
    ventas      = @(Rows "SELECT SUM(MontoEfectivo) AS Efectivo, SUM(MontoDebito) AS Debito, SUM(MontoCredito) AS Transferencia, SUM(MontoOtro) AS Otro FROM Ventas WHERE FlagDeleted <> 1 AND NumeroCaja = 1 AND CONVERT(NVARCHAR, FechaVenta, 120) >= '$since'")
    movimientos = @(Rows "SELECT Fecha, Ingreso, Retiro, Comentario, Usuario FROM RetiroIngreso_caja WHERE NumeroCaja = 1 AND CONVERT(NVARCHAR, Fecha, 120) >= '$since' ORDER BY Fecha")
    mesas       = @(Rows 'SELECT Id, EtiquetaBoton, NombreBoton, MesaActiva, HoraInicio FROM MesasPool WHERE Operativa = 1 AND Id > 0 ORDER BY Id')
    productos   = @(Rows 'SELECT P.IdProducto, P.CodigoBarras, P.NombreProducto, P.DescripProducto, P.Stock, P.Prec_UnitCompra, P.Prec_UnitVenta, P.TipoProducto, P.FlagRebaja, P.EsPool, C.Nombre AS Categoria, S.Nombre AS Subcategoria FROM Productos P LEFT JOIN SubSubCategoria X ON X.IdSubSubCategoria = P.IdSubSubCategoria LEFT JOIN SubCategoria S ON S.IdSubCategoria = X.IdSubCategoria LEFT JOIN Categoria C ON C.IdCategoria = S.IdCategoria WHERE P.FlagEliminado = 0 ORDER BY P.NombreProducto')
    bases       = @(Rows 'SELECT IdPadre, IdBase, StockRebaja FROM ProductosBase')
    consumos    = @(Rows 'SELECT V.Mesa, D.IdProducto, D.CantidadArticulo, D.PrecioUnitario, P.NombreProducto FROM Mesero_Ventas_Detalle D INNER JOIN MeseroVentas V ON V.IdVenta = D.IdVenta INNER JOIN Productos P ON P.IdProducto = D.IdProducto WHERE V.FlagDeleted <> 1 AND V.FlagCierreVta = 0 AND D.CantidadArticulo > 0 AND P.EsPool <> 99')
    clientes    = @(Rows 'SELECT IdClientePool, RutCliente, Nombre, Apodo, Celular, Email, Observacion FROM ClientePool WHERE IdClientePool <> 0 ORDER BY Nombre')
    deudas      = @(Rows 'SELECT IdVenta, FechaVenta, TotalVenta, TotalDescuento, Mesa, IdClientePool FROM Ventas WHERE FlagDeleted <> 1 AND FlagCierreVta = 0 AND IdClientePool <> 0 ORDER BY FechaVenta')
    detalles    = @(Rows 'SELECT D.IdVenta, D.IdProducto, D.CantidadArticulo, D.PrecioUnitario, D.PrecioTotal, D.DetallePool, P.NombreProducto, P.EsPool FROM Ventas_Detalle D INNER JOIN Ventas V ON V.IdVenta = D.IdVenta INNER JOIN Productos P ON P.IdProducto = D.IdProducto WHERE V.FlagDeleted <> 1 AND V.FlagCierreVta = 0 AND V.IdClientePool <> 0 AND D.CantidadArticulo > 0')
    meseros     = @(Rows 'SELECT IdMesero, NombreMesero FROM Mesero')
    ajustes     = @(Rows 'SELECT TiempoMinimo, HoraIniRecargo, HoraFinRecargo, PorcentajeRecargo FROM Parametros')
  }
  $db.Close()
} catch {
  $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
  $out = @{ error = $e.Message }
}
$bytes = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json $out -Depth 4 -Compress))
$stream = [Console]::OpenStandardOutput(); $stream.Write($bytes, 0, $bytes.Length); $stream.Flush()
