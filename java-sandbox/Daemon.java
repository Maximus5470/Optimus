import javax.tools.*;
import java.io.*;
import java.lang.reflect.*;
import java.net.*;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;

/**
 * High-performance JVM Daemon with TCP socket communication.
 * Listens on port 9000 for JSON job requests.
 * Uses in-process class loading for maximum speed.
 */
public class Daemon {
    private static final int PORT = 9000;
    private static final Path WORK_DIR = Paths.get("/sandbox/work");
    private static final JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();

    public static void main(String[] args) {
        int port = PORT;
        if (args.length > 0) {
            try {
                port = Integer.parseInt(args[0]);
            } catch (NumberFormatException ignored) {
            }
        }

        try {
            Files.createDirectories(WORK_DIR);
        } catch (IOException e) {
            System.err.println("Failed to create work dir: " + e.getMessage());
        }

        System.err.println("Starting Daemon on port " + port);

        try (ServerSocket server = new ServerSocket(port)) {
            System.err.println("DAEMON_READY");
            System.err.flush();

            while (true) {
                try {
                    Socket client = server.accept();
                    // Handle each connection in the same thread for simplicity
                    // (can be made concurrent if needed)
                    handleClient(client);
                } catch (IOException e) {
                    System.err.println("Client error: " + e.getMessage());
                }
            }
        } catch (IOException e) {
            System.err.println("Server error: " + e.getMessage());
            System.exit(1);
        }
    }

    private static void handleClient(Socket client) {
        try (BufferedReader in = new BufferedReader(new InputStreamReader(client.getInputStream()));
                PrintWriter out = new PrintWriter(client.getOutputStream(), true)) {

            String jobJson = in.readLine();
            if (jobJson == null || jobJson.trim().isEmpty()) {
                out.println("{\"success\":false,\"error\":\"Empty request\"}");
                return;
            }

            long startTime = System.currentTimeMillis();
            String result = processJob(jobJson.trim());
            long totalTime = System.currentTimeMillis() - startTime;

            System.err.println("Job processed in " + totalTime + "ms");
            out.println(result);

        } catch (Exception e) {
            System.err.println("Handler error: " + e.getMessage());
        } finally {
            try {
                client.close();
            } catch (IOException ignored) {
            }
        }
    }

    private static String processJob(String jobJson) {
        try {
            String className = extractString(jobJson, "class_name", "Main");
            String sourceCode = extractString(jobJson, "source_code", "");
            List<String> inputs = extractArray(jobJson, "inputs");
            int timeout = extractInt(jobJson, "timeout", 5000);

            // Cleanup previous
            cleanup();

            // Write source
            Path sourceFile = WORK_DIR.resolve(className + ".java");
            Files.writeString(sourceFile, sourceCode);

            // Compile in-process (fast, no subprocess)
            DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
            try (StandardJavaFileManager fileManager = compiler.getStandardFileManager(diagnostics, null, null)) {
                fileManager.setLocation(StandardLocation.CLASS_OUTPUT, List.of(WORK_DIR.toFile()));

                Iterable<? extends JavaFileObject> units = fileManager
                        .getJavaFileObjectsFromFiles(List.of(sourceFile.toFile()));

                boolean success = compiler.getTask(null, fileManager, diagnostics, null, null, units).call();

                if (!success) {
                    StringBuilder errors = new StringBuilder();
                    for (Diagnostic<?> d : diagnostics.getDiagnostics()) {
                        errors.append("Line ").append(d.getLineNumber()).append(": ")
                                .append(d.getMessage(null)).append("\n");
                    }
                    return "{\"success\":false,\"compile_error\":true,\"compile_log\":\"" +
                            escapeJson(errors.toString()) + "\"}";
                }
            }

            // Run each test case using in-process class loading
            List<String> outputs = new ArrayList<>();
            List<Long> times = new ArrayList<>();
            List<String> errors = new ArrayList<>();

            for (String input : inputs) {
                long start = System.currentTimeMillis();
                String output = "";
                String error = "";

                try {
                    // Use isolated class loader
                    URL[] urls = { WORK_DIR.toUri().toURL() };
                    try (URLClassLoader loader = new URLClassLoader(urls, Daemon.class.getClassLoader())) {
                        Class<?> clazz = loader.loadClass(className);
                        Method main = clazz.getMethod("main", String[].class);

                        // Redirect streams
                        PrintStream oldOut = System.out;
                        PrintStream oldErr = System.err;
                        InputStream oldIn = System.in;

                        ByteArrayOutputStream outStream = new ByteArrayOutputStream();
                        ByteArrayOutputStream errStream = new ByteArrayOutputStream();
                        ByteArrayInputStream inStream = new ByteArrayInputStream(input.getBytes());

                        System.setOut(new PrintStream(outStream));
                        System.setErr(new PrintStream(errStream));
                        System.setIn(inStream);

                        try {
                            ExecutorService executor = Executors.newSingleThreadExecutor();
                            Future<?> future = executor.submit(() -> {
                                try {
                                    main.invoke(null, (Object) new String[0]);
                                } catch (Exception e) {
                                    throw new RuntimeException(e.getCause() != null ? e.getCause() : e);
                                }
                            });

                            try {
                                future.get(timeout, TimeUnit.MILLISECONDS);
                            } catch (TimeoutException e) {
                                future.cancel(true);
                                error = "TIME_LIMIT_EXCEEDED";
                            } catch (ExecutionException e) {
                                Throwable cause = e.getCause();
                                if (cause instanceof RuntimeException && cause.getCause() != null) {
                                    cause = cause.getCause();
                                }
                                error = "RUNTIME_ERROR: " + cause.getClass().getSimpleName() +
                                        (cause.getMessage() != null ? ": " + cause.getMessage() : "");
                            }

                            executor.shutdownNow();
                        } finally {
                            System.setOut(oldOut);
                            System.setErr(oldErr);
                            System.setIn(oldIn);
                        }

                        output = outStream.toString().trim();
                        if (error.isEmpty() && errStream.size() > 0) {
                            String stderr = errStream.toString().trim();
                            if (stderr.contains("Exception") || stderr.contains("Error")) {
                                error = stderr;
                            }
                        }
                    }
                } catch (ClassNotFoundException e) {
                    error = "CLASS_NOT_FOUND: " + e.getMessage();
                } catch (NoSuchMethodException e) {
                    error = "NO_MAIN_METHOD";
                } catch (Exception e) {
                    error = "RUNTIME_ERROR: " + e.getMessage();
                }

                long elapsed = System.currentTimeMillis() - start;
                outputs.add(output);
                times.add(elapsed);
                errors.add(error);
            }

            // Build response
            StringBuilder response = new StringBuilder();
            response.append("{\"success\":true,\"outputs\":[");
            for (int i = 0; i < outputs.size(); i++) {
                if (i > 0)
                    response.append(",");
                response.append("\"").append(escapeJson(outputs.get(i))).append("\"");
            }
            response.append("],\"times\":[");
            for (int i = 0; i < times.size(); i++) {
                if (i > 0)
                    response.append(",");
                response.append(times.get(i));
            }
            response.append("],\"errors\":[");
            for (int i = 0; i < errors.size(); i++) {
                if (i > 0)
                    response.append(",");
                response.append("\"").append(escapeJson(errors.get(i))).append("\"");
            }
            response.append("],\"compile_log\":\"\"}");

            cleanup();
            return response.toString();

        } catch (Exception e) {
            return "{\"success\":false,\"error\":\"" + escapeJson(e.getMessage()) + "\"}";
        }
    }

    private static void cleanup() {
        try {
            if (Files.exists(WORK_DIR)) {
                Files.walk(WORK_DIR)
                        .filter(p -> p.toString().endsWith(".class") || p.toString().endsWith(".java"))
                        .forEach(p -> {
                            try {
                                Files.deleteIfExists(p);
                            } catch (IOException ignored) {
                            }
                        });
            }
        } catch (IOException ignored) {
        }
    }

    private static String extractString(String json, String key, String def) {
        int i = json.indexOf("\"" + key + "\"");
        if (i < 0)
            return def;
        int colon = json.indexOf(":", i);
        if (colon < 0)
            return def;
        int start = json.indexOf("\"", colon);
        if (start < 0)
            return def;

        StringBuilder sb = new StringBuilder();
        boolean esc = false;
        for (int j = start + 1; j < json.length(); j++) {
            char c = json.charAt(j);
            if (esc) {
                if (c == 'n')
                    sb.append('\n');
                else if (c == 't')
                    sb.append('\t');
                else if (c == 'r')
                    sb.append('\r');
                else
                    sb.append(c);
                esc = false;
            } else if (c == '\\')
                esc = true;
            else if (c == '"')
                break;
            else
                sb.append(c);
        }
        return sb.toString();
    }

    private static int extractInt(String json, String key, int def) {
        int i = json.indexOf("\"" + key + "\"");
        if (i < 0)
            return def;
        int colon = json.indexOf(":", i);
        if (colon < 0)
            return def;
        StringBuilder sb = new StringBuilder();
        for (int j = colon + 1; j < json.length(); j++) {
            char c = json.charAt(j);
            if (Character.isDigit(c))
                sb.append(c);
            else if (sb.length() > 0)
                break;
        }
        return sb.length() > 0 ? Integer.parseInt(sb.toString()) : def;
    }

    private static List<String> extractArray(String json, String key) {
        List<String> result = new ArrayList<>();
        int i = json.indexOf("\"" + key + "\"");
        if (i < 0)
            return result;
        int start = json.indexOf("[", i);
        if (start < 0)
            return result;

        int depth = 0;
        int end = start;
        for (int j = start; j < json.length(); j++) {
            char c = json.charAt(j);
            if (c == '[')
                depth++;
            else if (c == ']') {
                depth--;
                if (depth == 0) {
                    end = j;
                    break;
                }
            }
        }

        String content = json.substring(start + 1, end);
        boolean inStr = false, esc = false;
        StringBuilder cur = new StringBuilder();
        for (int j = 0; j < content.length(); j++) {
            char c = content.charAt(j);
            if (esc) {
                if (c == 'n')
                    cur.append('\n');
                else if (c == 't')
                    cur.append('\t');
                else
                    cur.append(c);
                esc = false;
            } else if (c == '\\' && inStr)
                esc = true;
            else if (c == '"') {
                if (inStr) {
                    result.add(cur.toString());
                    cur = new StringBuilder();
                }
                inStr = !inStr;
            } else if (inStr)
                cur.append(c);
        }
        return result;
    }

    private static String escapeJson(String s) {
        if (s == null)
            return "";
        return s.replace("\\", "\\\\").replace("\"", "\\\"")
                .replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t");
    }
}
