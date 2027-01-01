#!/usr/bin/env python3
"""Makes up the sample data. Nothing here belongs to a real person. Usage: python3 tools/sample.py

The app is in Spanish and shares its JSON keys with the iPhone app, so keys and texts stay in Spanish."""
import datetime as dt, json, math, pathlib, random
R = random.Random(2027); TODAY = dt.date(2027, 9, 14); D = dt.timedelta
iso = lambda d: d.isoformat()
def purchase(d):
    k, c, a, b = R.choice([("Mercado", "Tienda del barrio", 40, 220), ("Restaurantes", "Café Nube", 15, 90), ("Transporte", "Taxi", 9, 35), ("Casa", "Ferretería Sol", 30, 260), ("Ocio", "Cine Central", 25, 110), ("Ropa", "Almacén Lino", 60, 320)])
    return {"f": iso(d), "m": iso(d)[:7], "c": c, "k": k, "v": R.randrange(a, b) * 1000, "b": R.choice(["Banco Uno", "Banco Dos"])}
purchases = sorted((purchase(dt.date(2027, 1, 1) + D(days=R.randrange((TODAY - dt.date(2027, 1, 1)).days))) for _ in range(190)), key=lambda c: c["f"])
month = lambda m, n: {"key": f"2027-{m:02}", "ingresos": 6400000, "gastos": 6400000 - n, "secciones": {"Esenciales": 2350000, "Ahorros": 1600000, "Universidad": 900000, "Gustos": 6400000 - n - 4850000}}
trained = [TODAY - D(days=i) for i in range(84) if (TODAY - D(days=i)).weekday() in (0, 1, 3, 5) and R.random() < .86]
monday = TODAY - D(days=TODAY.weekday())
exercises = [("Sentadilla", 92.5, 6), ("Peso muerto", 115, 5), ("Press de banca", 62.5, 8), ("Remo con barra", 60, 10), ("Press militar", 40, 8), ("Zancadas", 24, 12)]
days = {iso(TODAY - D(days=i)): {"pasos": R.randrange(5200, 12800), "ejercicio": R.randrange(18, 92), "sueno": round(R.uniform(5.8, 8.4), 2), "reposo": R.randrange(52, 60), "kcal": R.randrange(380, 820), "vfc": R.randrange(48, 74), "vo2": round(R.uniform(43, 45), 1)} for i in range(20)}
days[iso(TODAY)] = {"pasos": 6240, "ejercicio": 34, "sueno": 7.4, "reposo": 54, "kcal": 410, "vfc": 63}
P = []
def position(name, app, kind, currency, amount, price, cost, pct=None, rate=None, trm=4100):
    n = amount * (price or 1); f = trm if currency == "USD" else 1
    day = n * f * (pct / 100 if pct else rate / 365)
    P.append({"id": name.lower().replace(" ", "-"), "nombre": name, "app": app, "tipo": kind, "ticker": None if kind == "efectivo" else name[:4].upper(), "moneda": currency, "cantidad": amount, "precio": price, "costo": cost, "nativo": n, "cop": n * f, "dia": day, "diaPct": pct, "tasa": rate, "gana": n - cost, "costoCop": cost * f})
position("Ahorro en dólares", "Alcancía", "efectivo", "USD", 1850, None, 1790, rate=.055)
position("Fondo mundial", "Bolsillo", "fondo", "COP", 250, 16840, 3800000, pct=.4)
position("Energía Andina", "Bolsillo", "accion", "COP", 620, 3120, 1700000, pct=-.8)
position("Semillas Inc.", "Brote", "accion", "USD", 6.5, 88.4, 498, pct=1.7)
position("Bitcoin", "Brote", "cripto", "USD", .0042, 96000, 372, pct=-1.2)
total = sum(p["cop"] for p in P); variable = sum(p["cop"] for p in P if p["ticker"]); v = variable * .88; series = []
for i in range(60): v += variable * .002 + math.sin(i / 5) * variable * .004 + R.uniform(-1, 1) * variable * .006; series.append([iso(TODAY - D(days=59 - i)), round(v)])
series[-1][1] = round(variable)
courses = [("Cálculo integral", 4), ("Estadística", 3), ("Historia económica", 3), ("Microeconomía", 4), ("Programación", 3)]
data = {
 "hoy": iso(TODAY), "nombre": "Alex", "trm": 4100, "errores": [], "meses": [month(8, 720000), month(9, 910000), month(10, 850000)], "compras": purchases,
 "cuotas": [{"n": i + 1, "fecha": f"2027-{6 + i:02}-05", "valor": 320000, "pagada": i < 4} for i in range(6)],
 "fondos": [{"nombre": "Matrícula", "monto": 4200000, "fecha": "2027-12-10", "saldo": 2900000}, {"nombre": "Viaje al mar", "monto": 3000000, "fecha": "2027-11-20", "saldo": 2250000}],
 "meDeben": [{"persona": "Sam", "pendiente": 180000}],
 "agenda": [{"fecha": "2027-09-14", "titulo": "Almuerzo con el equipo", "tipo": "google", "ini": 750, "fin": 810}, {"fecha": "2027-09-16", "titulo": "Odontología", "tipo": "salud", "ini": 540, "fin": 585, "lugar": "Consultorio 204"}, {"fecha": "2027-09-24", "titulo": "Feria de software", "tipo": "google", "hasta": "2027-09-26"}, {"fecha": "2027-10-02", "titulo": "Revisión de la bici", "tipo": "moto"}],
 "calendario": {"eventos": [{"fecha": "2027-10-18", "titulo": "Día de la Raza", "tipo": "festivo"}, {"fecha": "2027-11-01", "titulo": "Todos los Santos", "tipo": "festivo"}, {"fecha": "2027-11-15", "titulo": "Independencia de Cartagena", "tipo": "festivo"}, {"fecha": "2027-12-08", "titulo": "Inmaculada Concepción", "tipo": "festivo"}, {"fecha": "2027-12-25", "titulo": "Navidad", "tipo": "festivo"}, {"fecha": "2027-10-04", "hasta": "2027-10-09", "titulo": "Receso", "tipo": "uni", "sinClase": True}]},
 "tareas": [{"id": "t1", "texto": "Enviar el informe de ventas", "hecha": False, "fecha": "2027-09-14", "area": "Trabajo"}, {"id": "t2", "texto": "Estudiar para el parcial", "hecha": False, "fecha": "2027-09-15", "area": "Universidad"}, {"id": "t3", "texto": "Regar las plantas", "hecha": True, "fecha": "2027-09-14", "area": "Personal"}, {"id": "t4", "texto": "Comprar proteína", "hecha": False, "fecha": None, "area": "Salud"}, {"id": "t5", "texto": "Preparar la demo", "hecha": False, "fecha": "2027-09-17", "area": "Trabajo"}],
 "metas": [{"id": "m1", "texto": "Correr 10 km sin parar", "area": "Salud", "avance": 80, "fecha": "2027-11-28"}, {"id": "m2", "texto": "Leer 20 libros", "area": "Personal", "avance": 65, "fecha": None}, {"id": "m3", "texto": "Publicar mi app en Rust", "area": "Trabajo", "avance": 90, "fecha": "2027-10-15"}],
 "habitos": {"lista": [{"id": "h1", "nombre": "Entrenar"}, {"id": "h2", "nombre": "Caminar 8.000 pasos"}, {"id": "h3", "nombre": "Leer un rato"}, {"id": "h4", "nombre": "Tomar agua"}], "marcas": {iso(monday): ["h3", "h4"], iso(TODAY): ["h4"]}, "dias": {iso(TODAY): {"animo": 4}}},
 "fuentes": {k: {"nombre": n, "estado": "ok", "error": None, "leido": None} for k, n in (("jira", "Jira"), ("google", "Google Calendar"), ("hevy", "Hevy"), ("reloj", "el reloj"))},
 "jira": {"sitio": "https://example.com", "abiertas": [{"clave": "APP-214", "titulo": "Buscar por nombre en la lista de clientes", "estado": "En curso", "mov": "2027-09-13"}, {"clave": "APP-220", "titulo": "Avisar cuando falla un pago", "estado": "Por hacer", "mov": "2027-09-10"}, {"clave": "APP-221", "titulo": "Modo oscuro en el panel", "estado": "En revisión", "mov": "2027-09-12"}], "hechas": [{"clave": f"APP-{208 - i}", "titulo": t, "estado": "Hecho", "mov": iso(TODAY - D(days=3 + i * 4))} for i, t in enumerate(["Exportar a CSV", "Arreglar el redondeo del total", "Nueva pantalla de inicio", "Mejorar el tiempo de carga", "Tildes en los correos", "Filtro por fechas"])]},
 "uni": {"carrera": "Economía", "periodo": "2027-1", "requeridos": 140, "siguiente": "2027-2", "inicio": "2027-08-09", "fin": "2027-12-04", "notas": [{"codigo": f"E{i}", "materia": n, "creditos": c, "m1": round(R.uniform(3.4, 4.9), 1), "m2": round(R.uniform(3.4, 4.9), 1), "m3": round(R.uniform(3.4, 4.9), 1)} for i, (n, c) in enumerate(courses)],
   "historial": [{"codigo": f"E{i}", "creditos": c, "periodo": "2027-1", "nota": round(R.uniform(3.8, 4.7), 1)} for i, (n, c) in enumerate(courses)] + [{"codigo": f"A{i}", "creditos": 3, "periodo": "2026-2", "nota": round(R.uniform(3.7, 4.8), 1)} for i in range(22)],
   "clases": [{"nombre": "Macroeconomía", "corto": "Macro", "creditos": 4, "aula": "Salón 301", "franjas": [[1, 18, 20], [3, 18, 20]]}, {"nombre": "Econometría", "corto": "Econometría", "creditos": 4, "aula": "Sala de cómputo 2", "franjas": [[2, 18, 20], [4, 18, 20]]}, {"nombre": "Teoría de juegos", "corto": "Juegos", "creditos": 3, "aula": "Salón 112", "franjas": [[2, 20, 22]]}, {"nombre": "Inglés", "corto": "Inglés", "creditos": 2, "aula": "Virtual", "franjas": [[6, 8, 10]]}]},
 "paquetes": [{"texto": "Audífonos", "tienda": "Tienda Azul", "pedido": "A-1", "estado": 2, "llega": "2027-09-18", "mov": "2027-09-12"}, {"texto": "Teclado compacto", "tienda": "Tienda Azul", "pedido": "A-2", "estado": 1, "llega": "2027-09-29", "mov": "2027-09-08"}, {"texto": "Libro de Rust", "tienda": "Librería", "pedido": "B-7", "estado": 3, "llega": "2027-09-05", "mov": "2027-09-04"}],
 "vision": [{"id": "v1", "texto": "Despertar con vista al mar", "foto": False}, {"id": "v2", "texto": "Un proyecto propio que la gente use", "foto": False}, {"id": "v3", "texto": "Más tiempo con quienes quiero", "foto": False}],
 "salud": {"hevy": True, "reloj": True, "anio": 138, "mes": sum(d > TODAY - D(days=30) for d in trained), "semana": sum(d >= monday for d in trained), "racha": 12, "entrenados": sorted(iso(d) for d in trained), "dias": days, "peso": [["2027-01-12", 71.4], ["2027-09-10", 69.8]],
   "semanas": [{"lunes": iso(monday - D(weeks=11 - i)), "dias": sum(monday - D(weeks=11 - i) <= d < monday - D(weeks=10 - i) for d in trained)} for i in range(12)],
   "lista": [{"fecha": iso(d), "titulo": "Cuerpo completo" if d == trained[0] else R.choice(["Pierna", "Empuje", "Espalda"]), "app": "Hevy", "min": R.randrange(48, 82), "series": R.randrange(14, 24), "kg": R.randrange(5200, 9800), "ejercicios": R.randrange(5, 8), "kcal": R.randrange(280, 520)} for d in trained[:8]],
   "ejercicios": [{"nombre": n, "n": R.randrange(6, 14), "mejor": {"kg": k, "reps": r, "fecha": iso(trained[0])}, "ultimo": {"kg": k, "reps": r, "fecha": iso(trained[0])}, "cambio": R.randrange(-2, 14)} for n, k, r in exercises],
   "ultimo": {"fecha": iso(trained[0]), "titulo": "Cuerpo completo", "ejercicios": [{"nombre": n, "kg": k, "reps": r, "antes": {"kg": k - (2.5 if i % 2 else 0), "reps": r}, "record": i == 1, "desde": "2027-08-17"} for i, (n, k, r) in enumerate(exercises)]},
   "musculos": [["Piernas", 46], ["Espalda", 38], ["Pecho", 30], ["Hombros", 24], ["Brazos", 20], ["Abdomen", 14]]},
 "posiciones": P, "total": total, "serie": series}
pathlib.Path(__file__).parent.parent.joinpath("assets/sample.json").write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")))
print("done")
