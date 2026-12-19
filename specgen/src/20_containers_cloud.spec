# Containers, Kubernetes, virtualization, IaC and cloud CLIs

# Options shared by docker/podman run and create
%ctr_create_opts:
  -i,--interactive: Keep STDIN open even if not attached
  -t,--tty: Allocate a pseudo-TTY
  --rm: Remove the container when it exits
  --name <name>: Assign a name to the container
  -p,--publish <ports>: Publish a container port to the host
  -P,--publish-all: Publish all exposed ports to random ports
  -v,--volume <volume>: Bind mount a volume
  --mount <mount>: Attach a filesystem mount to the container
  -e,--env <var>: Set environment variables
  --env-file <file:file>: Read environment variables from a file
  -w,--workdir <dir>: Working directory inside the container
  -u,--user <user>: Username or UID to run as
  --network,--net <network>: Connect the container to a network
  --restart <policy:{no|on-failure|always|unless-stopped}>: Restart policy
  --entrypoint <command>: Override the default entrypoint
  -h,--hostname <name>: Container host name
  --privileged: Give extended privileges to the container
  --cpus <n:number>: Number of CPUs
  -m,--memory <bytes>: Memory limit
  -l,--label <label>: Set metadata on the container
  --add-host <mapping>: Add a custom host-to-IP mapping
  --platform <platform>: Set platform if the image is multi-platform
  --pull <policy:{always|missing|never}>: Pull the image before running
  --cap-add <cap>: Add Linux capabilities
  --cap-drop <cap>: Drop Linux capabilities
  --device <device>: Add a host device to the container
  --init: Run an init inside the container
  --read-only: Mount the root filesystem as read only
  --tmpfs <mount>: Mount a tmpfs directory
  --dns <ip>: Set custom DNS servers
  --shm-size <bytes>: Size of /dev/shm
  --ulimit <limit>: Ulimit options
  --security-opt <option>: Security options
  --expose <port:port>: Expose a port or a range of ports
  --log-driver <driver>: Logging driver for the container
  --stop-signal <signal:signal>: Signal to stop the container
  --health-cmd <command>: Command to run to check health

docker: Build, ship and run containers
  --config <dir:dir>: Location of client config files
  -c,--context <context>: Name of the context to use
  -D,--debug: Enable debug mode
  -H,--host <socket>: Daemon socket to connect to
  -l,--log-level <level:{debug|info|warn|error|fatal}>: Set the logging level
  --tls: Use TLS
  --tlsverify: Use TLS and verify the remote
  -v,--version: Print version information and quit
  --help: Show help
  run: Create and run a new container from an image
    &use ctr_create_opts
    -d,--detach: Run the container in the background
    -a,--attach <stream:{stdin|stdout|stderr}>: Attach to STDIN, STDOUT or STDERR
    --detach-keys <keys>: Override the key sequence for detaching
    --gpus <gpus>: GPU devices to add to the container
    <image:image> [command:command] [arg]...
  create: Create a new container
    &use ctr_create_opts
    --gpus <gpus>: GPU devices to add to the container
    <image:image> [command:command] [arg]...
  exec: Execute a command in a running container
    -d,--detach: Run the command in the background
    -i,--interactive: Keep STDIN open even if not attached
    -t,--tty: Allocate a pseudo-TTY
    -e,--env <var>: Set environment variables
    -u,--user <user>: Username or UID to run as
    -w,--workdir <dir>: Working directory inside the container
    --privileged: Give extended privileges to the command
    --detach-keys <keys>: Override the key sequence for detaching
    <container:container> <command:command> [arg]...
  ps: List containers
    -a,--all: Show all containers, not just running
    -q,--quiet: Only display container IDs
    -f,--filter <filter>: Filter output, e.g. status=exited
    --format <format>: Format output with a Go template or json
    -n,--last <n:number>: Show the n last created containers
    -l,--latest: Show the latest created container
    -s,--size: Display total file sizes
    --no-trunc: Do not truncate output
  logs: Fetch the logs of a container
    -f,--follow: Follow log output
    -n,--tail <n>: Number of lines to show from the end
    -t,--timestamps: Show timestamps
    --since <time>: Show logs since a timestamp or duration
    --until <time>: Show logs before a timestamp or duration
    --details: Show extra details provided to logs
    <container:container>
  stop: Stop one or more running containers
    -t,--time <seconds:number>: Seconds to wait before killing
    -s,--signal <signal:signal>: Signal to send to the container
    <container:container>...
  start: Start one or more stopped containers
    -a,--attach: Attach STDOUT/STDERR and forward signals
    -i,--interactive: Attach the container's STDIN
    --detach-keys <keys>: Override the key sequence for detaching
    <container:container>...
  restart: Restart one or more containers
    -t,--time <seconds:number>: Seconds to wait before killing
    -s,--signal <signal:signal>: Signal to send to the container
    <container:container>...
  rm: Remove one or more containers
    -f,--force: Force removal of a running container
    -v,--volumes: Remove anonymous volumes of the container
    -l,--link: Remove the specified link
    <container:container>...
  rmi: Remove one or more images
    -f,--force: Force removal of the image
    --no-prune: Do not delete untagged parents
    <image:image>...
  pull: Download an image from a registry
    -a,--all-tags: Download all tagged images in the repository
    -q,--quiet: Suppress verbose output
    --platform <platform>: Set platform if the image is multi-platform
    --disable-content-trust: Skip image verification
    <image:image>
  push: Upload an image to a registry
    -a,--all-tags: Push all tags of an image
    -q,--quiet: Suppress verbose output
    --disable-content-trust: Skip image signing
    <image:image>
  build: Build an image from a Dockerfile
    -t,--tag <name>: Name and optionally a tag (name:tag)
    -f,--file <file:file>: Name of the Dockerfile
    --build-arg <arg>: Set build-time variables
    --no-cache: Do not use cache when building the image
    --pull: Always attempt to pull newer base images
    --target <stage>: Set the target build stage
    --platform <platform>: Set target platforms for the build
    -q,--quiet: Suppress build output and print the image ID
    --progress <type:{auto|plain|tty|quiet|rawjson}>: Type of progress output
    --secret <secret>: Secret to expose to the build
    --ssh <spec>: SSH agent socket or keys to expose
    --label <label>: Set metadata for the image
    --network <network>: Networking mode for RUN instructions
    --cache-from <source>: External cache sources
    --cache-to <dest>: Cache export destinations
    --load: Load the result into the image store
    --push: Push the result to a registry
    -o,--output <output>: Output destination
    <context:path>
  images: List images
    -a,--all: Show all images, including intermediates
    -q,--quiet: Only show image IDs
    -f,--filter <filter>: Filter output, e.g. dangling=true
    --format <format>: Format output with a Go template or json
    --digests: Show digests
    --no-trunc: Do not truncate output
    [repository]
  inspect: Return low-level information on Docker objects
    -f,--format <format>: Format output with a Go template
    -s,--size: Display total file sizes for containers
    --type <type:{container|image|network|node|plugin|secret|service|volume|task|config}>: Only inspect objects of this type
    <name:container>...
  cp: Copy files between a container and the local filesystem
    -a,--archive: Archive mode, copy all uid/gid information
    -L,--follow-link: Always follow symbolic links in the source
    -q,--quiet: Suppress progress output
    <source:path> <destination:path>
  tag: Create a tag that refers to a source image
    <source:image> <target:image>
  login: Authenticate to a registry
    -u,--username <username>: Username
    -p,--password <password>: Password
    --password-stdin: Take the password from stdin
    [server:host]
  logout: Log out from a registry
    [server:host]
  stats: Display a live stream of container resource usage
    -a,--all: Show all containers, not just running
    --no-stream: Print a single snapshot and exit
    --no-trunc: Do not truncate output
    --format <format>: Format output with a Go template or json
    [container:container]...
  top: Display the running processes of a container
    <container:container> [ps-options]
  kill: Kill one or more running containers
    -s,--signal <signal:signal>: Signal to send to the container
    <container:container>...
  save: Save images to a tar archive
    -o,--output <file:file>: Write to a file instead of stdout
    <image:image>...
  load: Load an image from a tar archive or stdin
    -i,--input <file:file>: Read from a tar archive file
    -q,--quiet: Suppress the load output
  info: Display system-wide information
    -f,--format <format>: Format output with a Go template or json
  version: Show the Docker version information
    -f,--format <format>: Format output with a Go template or json
  attach: Attach to a running container's streams
    --no-stdin: Do not attach STDIN
    --detach-keys <keys>: Override the key sequence for detaching
    <container:container>
  pause: Pause all processes within containers
    <container:container>...
  unpause: Unpause all processes within containers
    <container:container>...
  rename: Rename a container
    <container:container> <new-name>
  port: List port mappings for a container
    <container:container> [port:port]
  wait: Block until containers stop, then print exit codes
    <container:container>...
  diff: Inspect changes to files on a container's filesystem
    <container:container>
  commit: Create a new image from a container's changes
    -a,--author <author>: Author of the new image
    -m,--message <msg>: Commit message
    -c,--change <instruction>: Apply a Dockerfile instruction
    <container:container> [repository]
  export: Export a container's filesystem as a tar archive
    -o,--output <file:file>: Write to a file instead of stdout
    <container:container>
  import: Create an image from a tarball
    -c,--change <instruction>: Apply a Dockerfile instruction
    -m,--message <msg>: Commit message for the image
    <file:path> [repository]
  history: Show the history of an image
    --no-trunc: Do not truncate output
    -q,--quiet: Only show image IDs
    --format <format>: Format output with a Go template or json
    <image:image>
  update: Update configuration of one or more containers
    --cpus <n:number>: Number of CPUs
    -m,--memory <bytes>: Memory limit
    --restart <policy:{no|on-failure|always|unless-stopped}>: Restart policy
    <container:container>...
  events: Get real-time events from the server
    -f,--filter <filter>: Filter output based on conditions
    --since <time>: Show events created since a timestamp
    --until <time>: Stream events until a timestamp
    --format <format>: Format output with a Go template or json
  search: Search Docker Hub for images
    -f,--filter <filter>: Filter output based on conditions
    --limit <n:number>: Maximum number of results
    --no-trunc: Do not truncate output
    --format <format>: Pretty-print search using a Go template
    <term>
  container: Manage containers
    ls,ps,list: List containers
      &copy docker ps
    run: Create and run a new container from an image
      &copy docker run
    create: Create a new container
      &copy docker create
    exec: Execute a command in a running container
      &copy docker exec
    logs: Fetch the logs of a container
      &copy docker logs
    start: Start one or more stopped containers
      &copy docker start
    stop: Stop one or more running containers
      &copy docker stop
    restart: Restart one or more containers
      &copy docker restart
    rm,remove: Remove one or more containers
      &copy docker rm
    kill: Kill one or more running containers
      &copy docker kill
    inspect: Display detailed information on containers
      -f,--format <format>: Format output with a Go template
      -s,--size: Display total file sizes
      <container:container>...
    cp: Copy files between a container and the local filesystem
      &copy docker cp
    top: Display the running processes of a container
      &copy docker top
    stats: Display a live stream of resource usage
      &copy docker stats
    attach: Attach to a running container's streams
      &copy docker attach
    pause: Pause all processes within containers
      &copy docker pause
    unpause: Unpause all processes within containers
      &copy docker unpause
    rename: Rename a container
      &copy docker rename
    port: List port mappings for a container
      &copy docker port
    wait: Block until containers stop, then print exit codes
      &copy docker wait
    diff: Inspect changes to files on a container's filesystem
      &copy docker diff
    commit: Create a new image from a container's changes
      &copy docker commit
    export: Export a container's filesystem as a tar archive
      &copy docker export
    update: Update configuration of one or more containers
      &copy docker update
    prune: Remove all stopped containers
      -f,--force: Do not prompt for confirmation
      --filter <filter>: Provide filter values, e.g. until=24h
  image: Manage images
    ls,list: List images
      &copy docker images
    build: Build an image from a Dockerfile
      &copy docker build
    pull: Download an image from a registry
      &copy docker pull
    push: Upload an image to a registry
      &copy docker push
    rm,remove: Remove one or more images
      &copy docker rmi
    inspect: Display detailed information on images
      -f,--format <format>: Format output with a Go template
      <image:image>...
    tag: Create a tag that refers to a source image
      &copy docker tag
    save: Save images to a tar archive
      &copy docker save
    load: Load an image from a tar archive or stdin
      &copy docker load
    history: Show the history of an image
      &copy docker history
    import: Create an image from a tarball
      &copy docker import
    prune: Remove unused images
      -a,--all: Remove all unused images, not just dangling
      -f,--force: Do not prompt for confirmation
      --filter <filter>: Provide filter values, e.g. until=24h
  volume: Manage volumes
    create: Create a volume
      -d,--driver <driver>: Volume driver name
      --label <label>: Set metadata for a volume
      -o,--opt <option>: Set driver specific options
      [name]
    ls,list: List volumes
      -q,--quiet: Only display volume names
      -f,--filter <filter>: Provide filter values, e.g. dangling=true
      --format <format>: Format output with a Go template or json
    inspect: Display detailed information on volumes
      -f,--format <format>: Format output with a Go template
      <volume>...
    rm,remove: Remove one or more volumes
      -f,--force: Force the removal of volumes
      <volume>...
    prune: Remove unused local volumes
      -a,--all: Remove all unused volumes, not just anonymous
      -f,--force: Do not prompt for confirmation
      --filter <filter>: Provide filter values
  network: Manage networks
    create: Create a network
      -d,--driver <driver:{bridge|overlay|macvlan|ipvlan|host|none}>: Driver to manage the network
      --subnet <cidr>: Subnet in CIDR format
      --gateway <ip>: IPv4 or IPv6 gateway for the subnet
      --ip-range <cidr>: Allocate container IPs from a sub-range
      --internal: Restrict external access to the network
      --attachable: Enable manual container attachment
      --label <label>: Set metadata on a network
      -o,--opt <option>: Set driver specific options
      --ipv6: Enable IPv6 networking
      <name>
    ls,list: List networks
      -q,--quiet: Only display network IDs
      -f,--filter <filter>: Provide filter values, e.g. driver=bridge
      --format <format>: Format output with a Go template or json
      --no-trunc: Do not truncate output
    inspect: Display detailed information on networks
      -f,--format <format>: Format output with a Go template
      <network>...
    rm,remove: Remove one or more networks
      -f,--force: Do not error if the network does not exist
      <network>...
    prune: Remove all unused networks
      -f,--force: Do not prompt for confirmation
      --filter <filter>: Provide filter values
    connect: Connect a container to a network
      --ip <ip>: IPv4 address
      --alias <alias>: Add a network-scoped alias
      <network> <container:container>
    disconnect: Disconnect a container from a network
      -f,--force: Force the container to disconnect
      <network> <container:container>
  system: Manage Docker
    df: Show Docker disk usage
      -v,--verbose: Show detailed information on space usage
      --format <format>: Format output with a Go template or json
    prune: Remove unused data
      -a,--all: Remove all unused images, not just dangling
      -f,--force: Do not prompt for confirmation
      --volumes: Prune anonymous volumes
      --filter <filter>: Provide filter values
    info: Display system-wide information
      -f,--format <format>: Format output with a Go template or json
    events: Get real-time events from the server
      &copy docker events
  builder: Manage builds
    build: Build an image from a Dockerfile
      &copy docker build
    prune: Remove build cache
      -a,--all: Remove all unused build cache
      -f,--force: Do not prompt for confirmation
      --filter <filter>: Provide filter values
  context: Manage contexts
    create: Create a context
      --docker <config>: Set the Docker endpoint
      --description <text>: Description of the context
      <name>
    ls,list: List contexts
      -q,--quiet: Only show context names
      --format <format>: Format output with a Go template or json
    use: Set the current Docker context
      <context>
    rm,remove: Remove one or more contexts
      -f,--force: Force removal of a context in use
      <context>...
    inspect: Display detailed information on contexts
      [context]...
    show: Print the name of the current context
    update: Update a context
      --docker <config>: Set the Docker endpoint
      --description <text>: Description of the context
      <context>
    export: Export a context to a tar archive
      <context> [file:file]
    import: Import a context from a tar or zip file
      <context> <file:file>
  buildx: Extended build capabilities with BuildKit
    build: Start a build
      &copy docker build
    bake: Build from a bake file
      -f,--file <file:file>: Build definition file
      --push: Shorthand for --set=*.output=type=registry
      --load: Shorthand for --set=*.output=type=docker
      --print: Print the options without building
      --set <override>: Override target value
      --no-cache: Do not use cache when building
      [target]...
    create: Create a new builder instance
      --name <name>: Builder instance name
      --driver <driver:{docker|docker-container|kubernetes|remote}>: Driver to use
      --use: Set the current builder instance
      --platform <platform>: Fixed platforms for the current node
      --bootstrap: Boot the builder after creation
      [context]
    ls: List builder instances
    use: Set the current builder instance
      <name>
    rm: Remove one or more builder instances
      [name]...
    inspect: Inspect current builder instance
      --bootstrap: Ensure the builder has booted
      [name]
    stop: Stop a builder instance
      [name]
    prune: Remove build cache
      -a,--all: Include internal and frontend images
      -f,--force: Do not prompt for confirmation
    du: Show disk usage
    imagetools: Commands to work on images in a registry
      inspect: Show details of an image in the registry
        <image:image>
      create: Create a new image based on source images
        -t,--tag <name>: Set reference for the new image
        <source:image>...
    version: Show buildx version information
  compose: Define and run multi-container applications
    -f,--file <file:file>: Compose configuration files
    -p,--project-name <name>: Project name
    --profile <profile>: Specify a profile to enable
    --env-file <file:file>: Specify an alternate environment file
    --project-directory <dir:dir>: Specify an alternate working directory
    --ansi <when:{never|always|auto}>: Control when to print ANSI control characters
    --dry-run: Execute command in dry run mode
    up: Create and start containers
      -d,--detach: Run containers in the background
      --build: Build images before starting containers
      --no-build: Do not build an image, even if it is missing
      --force-recreate: Recreate containers even if unchanged
      --no-recreate: Do not recreate existing containers
      --remove-orphans: Remove containers for undefined services
      --no-deps: Do not start linked services
      --pull <policy:{always|missing|never}>: Pull images before running
      --scale <service=num>: Scale a service to this many instances
      --abort-on-container-exit: Stop all containers if any stops
      --exit-code-from <service>: Return the exit code of this service
      -t,--timeout <seconds:number>: Shutdown timeout in seconds
      --wait: Wait for services to be running or healthy
      -V,--renew-anon-volumes: Recreate anonymous volumes
      --no-start: Do not start the services after creating them
      -w,--watch: Watch source code and rebuild on changes
      [service]...
    down: Stop and remove containers and networks
      -v,--volumes: Remove named and anonymous volumes
      --rmi <type:{local|all}>: Remove images used by services
      --remove-orphans: Remove containers for undefined services
      -t,--timeout <seconds:number>: Shutdown timeout in seconds
      [service]...
    ps: List containers
      -a,--all: Show all stopped containers
      -q,--quiet: Only display IDs
      --services: Display services
      --format <format>: Format output with a Go template or json
      --filter <filter>: Filter services by a property
      --status <status:{paused|restarting|removing|running|dead|created|exited}>: Filter services by status
      [service]...
    logs: View output from containers
      -f,--follow: Follow log output
      -n,--tail <n>: Number of lines to show from the end
      -t,--timestamps: Show timestamps
      --since <time>: Show logs since a timestamp or duration
      --until <time>: Show logs before a timestamp or duration
      --no-color: Produce monochrome output
      --no-log-prefix: Do not print a prefix in logs
      [service]...
    build: Build or rebuild services
      --no-cache: Do not use cache when building
      --pull: Always attempt to pull a newer image
      -q,--quiet: Do not print anything to stdout
      --build-arg <arg>: Set build-time variables
      --push: Push service images
      [service]...
    pull: Pull service images
      -q,--quiet: Pull without printing progress
      --ignore-pull-failures: Pull what it can and ignore failures
      --include-deps: Also pull services declared as dependencies
      [service]...
    push: Push service images
      --ignore-push-failures: Push what it can and ignore failures
      -q,--quiet: Push without printing progress
      [service]...
    exec: Execute a command in a running service container
      -d,--detach: Run the command in the background
      -e,--env <var>: Set environment variables
      -T,--no-TTY: Disable pseudo-TTY allocation
      -u,--user <user>: Run the command as this user
      -w,--workdir <dir>: Working directory for the command
      --index <n:number>: Index of the container if scaled
      --privileged: Give extended privileges to the process
      <service> <command:command> [arg]...
    run: Run a one-off command on a service
      -d,--detach: Run the container in the background
      --rm: Remove the container after it exits
      -e,--env <var>: Set environment variables
      --name <name>: Assign a name to the container
      -p,--publish <ports>: Publish a container port to the host
      --service-ports: Run with the service's ports enabled
      --no-deps: Do not start linked services
      --entrypoint <command>: Override the image entrypoint
      -T,--no-TTY: Disable pseudo-TTY allocation
      -u,--user <user>: Run as this username or UID
      -w,--workdir <dir>: Working directory inside the container
      -v,--volume <volume>: Bind mount a volume
      --build: Build the image before starting the container
      <service> [command:command] [arg]...
    restart: Restart service containers
      -t,--timeout <seconds:number>: Shutdown timeout in seconds
      --no-deps: Do not restart dependent services
      [service]...
    stop: Stop services
      -t,--timeout <seconds:number>: Shutdown timeout in seconds
      [service]...
    start: Start services
      [service]...
    config: Parse, resolve and render the compose file
      -q,--quiet: Only validate the configuration
      --services: Print the service names
      --volumes: Print the volume names
      --profiles: Print the profile names
      --images: Print the image names
      -o,--output <file:file>: Save to a file instead of stdout
      --format <format:{yaml|json}>: Output format
      --no-interpolate: Do not interpolate environment variables
      --resolve-image-digests: Pin image tags to digests
    ls: List running compose projects
      -a,--all: Show all stopped projects
      -q,--quiet: Only display project names
      --format <format:{table|json}>: Output format
      --filter <filter>: Filter output based on conditions
    rm: Remove stopped service containers
      -f,--force: Do not ask to confirm removal
      -s,--stop: Stop the containers first if needed
      -v,--volumes: Remove anonymous volumes
      [service]...
    kill: Force stop service containers
      -s,--signal <signal:signal>: Signal to send to the container
      --remove-orphans: Remove containers for undefined services
      [service]...
    pause: Pause services
      [service]...
    unpause: Unpause services
      [service]...
    top: Display the running processes
      [service]...
    images: List images used by the created containers
      -q,--quiet: Only display IDs
      --format <format:{table|json}>: Output format
      [service]...
    port: Print the public port for a port binding
      <service> <private-port:port>
    events: Receive real-time events from containers
      --json: Output events as a stream of JSON objects
      [service]...
    cp: Copy files between a service container and local disk
      <source:path> <destination:path>
    create: Create containers for a service
      --build: Build images before starting containers
      --force-recreate: Recreate containers even if unchanged
      --no-recreate: Do not recreate existing containers
      [service]...
    attach: Attach to a service's running container
      <service>
    stats: Display a live stream of resource usage
      --no-stream: Print a single snapshot and exit
      [service]
    watch: Watch build context and rebuild on changes
      --no-up: Do not build and start services first
      [service]...
    wait: Block until containers of services stop
      <service>...
    scale: Scale services
      <service=num>...
    version: Show the Docker Compose version information
      --short: Show only the version number

docker-compose: Define and run multi-container apps (standalone)
  &copy docker compose
  -v,--version: Show version information and quit

podman: Manage pods, containers and images
  -r,--remote: Access a remote Podman service
  -c,--connection <name>: Connection to use for remote Podman
  --url <url:url>: URL to access the Podman service
  --log-level <level:{debug|info|warn|error|fatal|panic}>: Log messages at and above this level
  -v,--version: Print the Podman version
  -h,--help: Show help
  run: Run a command in a new container
    &use ctr_create_opts
    -d,--detach: Run the container in the background
    -a,--attach <stream:{stdin|stdout|stderr}>: Attach to STDIN, STDOUT or STDERR
    --detach-keys <keys>: Override the key sequence for detaching
    --pod <pod>: Run the container in an existing pod
    --replace: Replace an existing container with the same name
    <image:image> [command:command] [arg]...
  create: Create but do not start a container
    &use ctr_create_opts
    --pod <pod>: Create the container in an existing pod
    --replace: Replace an existing container with the same name
    <image:image> [command:command] [arg]...
  exec: Run a process in a running container
    -d,--detach: Run the command in the background
    -i,--interactive: Keep STDIN open even if not attached
    -t,--tty: Allocate a pseudo-TTY
    -e,--env <var>: Set environment variables
    -u,--user <user>: Username or UID to run as
    -w,--workdir <dir>: Working directory inside the container
    -l,--latest: Act on the latest created container
    --privileged: Give extended privileges to the command
    <container:container> <command:command> [arg]...
  ps: List containers
    -a,--all: Show all containers, not just running
    -q,--quiet: Only display container IDs
    -f,--filter <filter>: Filter output based on conditions
    --format <format>: Pretty-print with a Go template or json
    -n,--last <n:number>: Show the n last created containers
    -l,--latest: Show the latest created container
    -s,--size: Display total file sizes
    -p,--pod: Print the pod each container belongs to
    --no-trunc: Do not truncate output
  logs: Fetch the logs of one or more containers
    -f,--follow: Follow log output
    --tail <n:number>: Number of lines to show from the end
    -t,--timestamps: Show timestamps
    --since <time>: Show logs since a timestamp or duration
    --until <time>: Show logs before a timestamp or duration
    -n,--names: Output the container name in the log
    -l,--latest: Act on the latest created container
    <container:container>...
  stop: Stop one or more containers
    -t,--time <seconds:number>: Seconds to wait before killing
    -a,--all: Stop all running containers
    -l,--latest: Act on the latest created container
    <container:container>...
  start: Start one or more containers
    -a,--attach: Attach to STDOUT and STDERR
    -i,--interactive: Attach the container's STDIN
    --all: Start all containers
    <container:container>...
  restart: Restart one or more containers
    -t,--time <seconds:number>: Seconds to wait before killing
    -a,--all: Restart all containers
    --running: Restart only running containers
    <container:container>...
  rm: Remove one or more containers
    -f,--force: Force removal of running containers
    -v,--volumes: Remove anonymous volumes of the container
    -a,--all: Remove all containers
    -t,--time <seconds:number>: Seconds to wait before killing
    <container:container>...
  rmi: Remove one or more images
    -f,--force: Force removal of the image
    -a,--all: Remove all images
    <image:image>...
  pull: Pull an image from a registry
    -q,--quiet: Suppress output information
    --platform <platform>: Specify the platform for the image
    -a,--all-tags: Pull all tagged images in the repository
    <image:image>
  push: Push an image to a specified destination
    -q,--quiet: Suppress output information
    <image:image> [destination]
  build: Build an image using instructions from Containerfiles
    -t,--tag <name>: Name and optionally a tag (name:tag)
    -f,--file <file:file>: Containerfile or Dockerfile to use
    --build-arg <arg>: Set build-time variables
    --no-cache: Do not use existing cached images
    --pull: Always pull newer base images
    --target <stage>: Set the target build stage
    --platform <platform>: Set target platforms for the build
    -q,--quiet: Refrain from announcing build instructions
    --layers: Cache intermediate layers
    <context:path>
  images: List images in local storage
    -a,--all: Show all images, including intermediates
    -q,--quiet: Only display image IDs
    -f,--filter <filter>: Filter output based on conditions
    --format <format>: Pretty-print with a Go template or json
    --digests: Show digests
    --no-trunc: Do not truncate output
    [image:image]
  inspect: Display the configuration of an object
    -f,--format <format>: Format output with a Go template or json
    -s,--size: Display total file size
    -t,--type <type:{all|container|image|network|pod|volume}>: Type of object to inspect
    <name:container>...
  cp: Copy files between a container and the local filesystem
    <source:path> <destination:path>
  tag: Add an additional name to a local image
    <source:image> <target:image>...
  login: Log in to a container registry
    -u,--username <username>: Username
    -p,--password <password>: Password
    --password-stdin: Take the password from stdin
    [registry:host]
  logout: Log out of a container registry
    -a,--all: Remove the cached credentials for all registries
    [registry:host]
  stats: Display a live stream of resource usage
    -a,--all: Show all containers
    --no-stream: Print a single snapshot and exit
    --format <format>: Pretty-print with a Go template or json
    [container:container]...
  top: Display the running processes of a container
    <container:container> [format-descriptors]...
  kill: Kill one or more running containers
    -s,--signal <signal:signal>: Signal to send to the container
    -a,--all: Signal all running containers
    <container:container>...
  save: Save images to an archive
    -o,--output <file:file>: Write to a file instead of stdout
    --format <format:{docker-archive|oci-archive|oci-dir|docker-dir}>: Save image to this format
    <image:image>...
  load: Load images from a container archive
    -i,--input <file:file>: Read from an archive file
    -q,--quiet: Suppress the output
  info: Display Podman system information
    -f,--format <format>: Format output with a Go template or json
  version: Display the Podman version information
    -f,--format <format>: Format output with a Go template or json
  attach: Attach to a running container
    --no-stdin: Do not attach STDIN
    --detach-keys <keys>: Override the key sequence for detaching
    <container:container>
  pause: Pause all processes in containers
    <container:container>...
  unpause: Unpause the processes in containers
    <container:container>...
  rename: Rename an existing container
    <container:container> <new-name>
  port: List port mappings for a container
    <container:container> [port:port]
  wait: Block on containers until they stop
    <container:container>...
  commit: Create a new image from a container's changes
    -a,--author <author>: Author of the new image
    -m,--message <msg>: Commit message
    -c,--change <instruction>: Apply a Containerfile instruction
    <container:container> [image]
  export: Export a container's filesystem as a tar archive
    -o,--output <file:file>: Write to a file instead of stdout
    <container:container>
  history: Show the history of an image
    --no-trunc: Do not truncate output
    -q,--quiet: Only show image IDs
    <image:image>
  search: Search a registry for an image
    --limit <n:number>: Limit the number of results
    -f,--filter <filter>: Filter output based on conditions
    <term>
  pod: Manage pods
    create: Create a new empty pod
      -n,--name <name>: Assign a name to the pod
      -p,--publish <ports>: Publish a port to the host
      --network <network>: Connect the pod to a network
      -l,--label <label>: Set metadata on the pod
    ls,ps,list: List pods
      -q,--quiet: Only print pod IDs
      --format <format>: Pretty-print with a Go template or json
      -f,--filter <filter>: Filter output based on conditions
    rm: Remove one or more stopped pods
      -f,--force: Stop running containers and remove the pod
      -a,--all: Remove all pods
      <pod>...
    start: Start one or more pods
      <pod>...
    stop: Stop one or more pods
      -t,--time <seconds:number>: Seconds to wait before killing
      <pod>...
    restart: Restart one or more pods
      <pod>...
    inspect: Display information about pods
      <pod>...
    kill: Send a signal to containers in a pod
      -s,--signal <signal:signal>: Signal to send
      <pod>...
    logs: Fetch logs for a pod
      -f,--follow: Follow log output
      <pod>
    top: Display the running processes in a pod
      <pod>
    stats: Display resource usage of pods
      <pod>...
    pause: Pause one or more pods
      <pod>...
    unpause: Unpause one or more pods
      <pod>...
    prune: Remove all stopped pods
      -f,--force: Do not prompt for confirmation
    exists: Check if a pod exists
      <pod>
  generate: Generate structured data from containers and pods
    systemd: Generate systemd units
      -n,--name: Use container or pod names instead of IDs
      --new: Create a new container on service start
      -f,--files: Write units to files instead of stdout
      --restart-policy <policy:{no|on-success|on-failure|on-abnormal|on-watchdog|on-abort|always}>: Systemd restart policy
      <name:container>
    kube: Generate Kubernetes YAML from containers or pods
      -s,--service: Also generate a Service object
      -f,--filename <file:file>: Write output to this file
      <name:container>...
  play: Play containers, pods or volumes from a structured file
    kube: Play a pod based on Kubernetes YAML
      --down: Stop pods defined in the YAML file
      --replace: Replace existing pods and containers
      <file:file>
  kube: Play containers, pods or volumes from Kubernetes YAML
    play: Create containers and pods from Kubernetes YAML
      --down: Stop pods defined in the YAML file
      --replace: Replace existing pods and containers
      <file:file>
    generate: Generate Kubernetes YAML from containers or pods
      -s,--service: Also generate a Service object
      -f,--filename <file:file>: Write output to this file
      <name:container>...
    down: Remove pods based on Kubernetes YAML
      <file:file>
  machine: Manage a virtual machine
    init: Initialize a virtual machine
      --cpus <n:number>: Number of CPUs
      -m,--memory <mib:number>: Memory in MiB
      --disk-size <gib:number>: Disk size in GiB
      --rootful: Run the machine in rootful mode
      --now: Start the machine now
      [name]
    start: Start an existing machine
      [name]
    stop: Stop an existing machine
      [name]
    ls,list: List machines
    ssh: SSH into an existing machine
      [name] [command:command]
    rm: Remove an existing machine
      -f,--force: Stop and remove the machine without prompting
      [name]
    inspect: Inspect an existing machine
      [name]...
    set: Set a virtual machine setting
      --rootful: Run the machine in rootful mode
      [name]
  system: Manage Podman
    prune: Remove unused data
      -a,--all: Remove all unused data
      -f,--force: Do not prompt for confirmation
      --volumes: Prune volumes
    df: Show Podman disk usage
      -v,--verbose: Show detailed information on disk usage
    info: Display Podman system information
    reset: Reset Podman storage
      -f,--force: Do not prompt for confirmation
    migrate: Migrate containers to a new Podman version
    connection: Manage remote API service destinations
      list,ls: List destinations
      add: Record a destination for remote service
        <name> <destination>
      remove,rm: Delete a destination
        <name>
      default: Set the default destination
        <name>
  volume: Manage volumes
    create: Create a new volume
      -d,--driver <driver>: Volume driver name
      -l,--label <label>: Set metadata for a volume
      -o,--opt <option>: Set driver specific options
      [name]
    ls,list: List volumes
      -q,--quiet: Print volume output in quiet mode
      -f,--filter <filter>: Filter volume output
    inspect: Display detailed information on volumes
      <volume>...
    rm,remove: Remove one or more volumes
      -f,--force: Remove a volume by force
      -a,--all: Remove all volumes
      <volume>...
    prune: Remove all unused volumes
      -f,--force: Do not prompt for confirmation
  network: Manage networks
    create: Create a network
      -d,--driver <driver:{bridge|macvlan|ipvlan}>: Driver to manage the network
      --subnet <cidr>: Subnet in CIDR format
      --gateway <ip>: IPv4 or IPv6 gateway for the subnet
      --internal: Restrict external access to the network
      [name]
    ls,list: List networks
      -q,--quiet: Display only network names
      -f,--filter <filter>: Filter network output
    inspect: Display the network configuration
      <network>...
    rm: Remove networks
      -f,--force: Remove containers using the network
      <network>...
    prune: Remove unused networks
      -f,--force: Do not prompt for confirmation
    connect: Add a container to a network
      <network> <container:container>
    disconnect: Disconnect a container from a network
      <network> <container:container>
  container: Manage containers
    ls,ps,list: List containers
      &copy podman ps
    prune: Remove all stopped containers
      -f,--force: Do not prompt for confirmation
  image: Manage images
    ls,list: List images in local storage
      &copy podman images
    rm: Remove one or more images
      &copy podman rmi
    prune: Remove unused images
      -a,--all: Remove all unused images, not just dangling
      -f,--force: Do not prompt for confirmation
    build: Build an image using instructions from Containerfiles
      &copy podman build
    pull: Pull an image from a registry
      &copy podman pull
    push: Push an image to a specified destination
      &copy podman push
    inspect: Display the configuration of an image
      <image:image>...
    tag: Add an additional name to a local image
      &copy podman tag
  secret: Manage secrets
    create: Create a new secret
      <name> <file:file>
    ls,list: List secrets
    rm: Remove one or more secrets
      <name>...
    inspect: Inspect a secret
      <name>...
  compose: Run compose workloads via an external provider
    [arg]...
  healthcheck: Manage health checks on containers
    run: Run the health check of a container
      <container:container>
  auto-update: Auto update containers according to their policy
    --dry-run: Check for pending updates
  unshare: Run a command in a modified user namespace
    [command:command] [arg]...
  events: Show Podman events
    -f,--filter <filter>: Filter output
    --since <time>: Show events created since a timestamp
  diff: Display changes to a container or image's filesystem
    <name:container>
  import: Import a tarball to create a filesystem image
    <file:path> [image]

%k8s_res:
  <type:{pods|po|deployments|deploy|services|svc|nodes|no|namespaces|ns|configmaps|cm|secrets|ingresses|ing|statefulsets|sts|daemonsets|ds|replicasets|rs|jobs|cronjobs|cj|persistentvolumes|pv|persistentvolumeclaims|pvc|serviceaccounts|sa|events|ev|endpoints|ep|storageclasses|sc|roles|rolebindings|clusterroles|clusterrolebindings|networkpolicies|netpol|horizontalpodautoscalers|hpa|customresourcedefinitions|crd|poddisruptionbudgets|pdb|all}> [name]...

%k8s_out:
  -o,--output <format:{json|yaml|wide|name|custom-columns|jsonpath|go-template|jsonpath-file|go-template-file|custom-columns-file}>: Output format

kubectl: Control Kubernetes clusters
  -n,--namespace <namespace>: Namespace scope for this request
  --context <context>: Kubeconfig context to use
  --kubeconfig <file:file>: Path to the kubeconfig file
  --cluster <cluster>: Kubeconfig cluster to use
  -s,--server <url:url>: Address of the Kubernetes API server
  --token <token>: Bearer token for API server authentication
  --as <user>: Username to impersonate for the operation
  --request-timeout <duration>: Time to wait before giving up on a request
  --insecure-skip-tls-verify: Do not verify the server certificate
  -v,--v <level:number>: Log level verbosity
  -h,--help: Show help
  get: Display one or many resources
    &use k8s_out
    -A,--all-namespaces: List objects across all namespaces
    -l,--selector <selector>: Filter on labels, e.g. app=web
    --field-selector <selector>: Filter on fields, e.g. status.phase=Running
    -w,--watch: Watch for changes after listing
    --watch-only: Watch for changes without listing first
    --show-labels: Show all labels as the last column
    -L,--label-columns <labels>: Show these labels as columns
    --sort-by <jsonpath>: Sort list by a JSONPath expression
    --no-headers: Do not print headers
    -f,--filename <file:path>: Get resources defined in a file
    -k,--kustomize <dir:dir>: Process a kustomization directory
    --ignore-not-found: Do not error if the resource is missing
    --show-kind: List the resource type for each object
    &use k8s_res
  describe: Show details of a resource or group of resources
    -A,--all-namespaces: Describe objects across all namespaces
    -l,--selector <selector>: Filter on labels
    -f,--filename <file:path>: Describe resources defined in a file
    --show-events: Display events related to the object
    &use k8s_res
  apply: Apply a configuration to a resource
    &use k8s_out
    -f,--filename <file:path>: File, directory or URL to apply
    -k,--kustomize <dir:dir>: Process a kustomization directory
    -R,--recursive: Process the directory recursively
    --dry-run <mode:{none|client|server}>: Only print what would be sent
    --server-side: Run apply on the server
    --force-conflicts: Win field ownership conflicts in server-side apply
    --force: Delete and re-create the resource if needed
    --prune: Delete resources not in the applied config
    -l,--selector <selector>: Filter on labels
    --wait: Wait for prune deletions to finish
    view-last-applied: View the last-applied-configuration annotation
      &use k8s_res
    set-last-applied: Set the last-applied-configuration annotation
      -f,--filename <file:path>: File with the configuration
    edit-last-applied: Edit the last-applied-configuration annotation
      &use k8s_res
  delete: Delete resources by file, type and name, or selector
    -f,--filename <file:path>: Delete resources defined in a file
    -k,--kustomize <dir:dir>: Process a kustomization directory
    -l,--selector <selector>: Filter on labels
    --all: Delete all resources of the given type
    -A,--all-namespaces: Delete across all namespaces
    --force: Immediately remove resources from the API
    --grace-period <seconds:number>: Seconds given to terminate gracefully
    --now: Signal resources for immediate shutdown
    --wait: Wait for resources to be gone before returning
    --cascade <mode:{background|foreground|orphan}>: Deletion cascading strategy
    --ignore-not-found: Treat missing resources as a success
    --dry-run <mode:{none|client|server}>: Only print what would be deleted
    -R,--recursive: Process the directory recursively
    &use k8s_res
  create: Create a resource from a file or stdin
    &use k8s_out
    -f,--filename <file:path>: File, directory or URL to create from
    --dry-run <mode:{none|client|server}>: Only print what would be sent
    --save-config: Save the config in an annotation
    deployment,deploy: Create a deployment
      --image <image:image>: Image to run
      -r,--replicas <n:number>: Number of replicas
      --port <port:port>: Port this container exposes
      <name>
    namespace,ns: Create a namespace
      <name>
    secret: Create a secret
      generic: Create a secret from files, dirs or literals
        --from-literal <key=value>: Specify a key and literal value
        --from-file <file:path>: Key files can be specified by path
        --from-env-file <file:file>: Read key=value pairs from a file
        --type <type>: The type of secret to create
        <name>
      docker-registry: Create a secret for a Docker registry
        --docker-server <server:host>: Server location for the registry
        --docker-username <username>: Username for registry auth
        --docker-password <password>: Password for registry auth
        --docker-email <email>: Email for the registry
        <name>
      tls: Create a TLS secret
        --cert <file:file>: Path to the PEM certificate
        --key <file:file>: Path to the private key
        <name>
    configmap,cm: Create a config map
      --from-literal <key=value>: Specify a key and literal value
      --from-file <file:path>: Key files can be specified by path
      --from-env-file <file:file>: Read key=value pairs from a file
      <name>
    service,svc: Create a service
      clusterip: Create a ClusterIP service
        --tcp <port-pair>: Port pairs
        <name>
      nodeport: Create a NodePort service
        --tcp <port-pair>: Port pairs
        --node-port <port:port>: Port used to expose on each node
        <name>
      loadbalancer: Create a LoadBalancer service
        --tcp <port-pair>: Port pairs
        <name>
      externalname: Create an ExternalName service
        --external-name <name>: External name of the service
        <name>
    job: Create a job
      --image <image:image>: Image to run
      --from <cronjob>: Create from a cronjob, e.g. cronjob/name
      <name> [command:command]...
    cronjob,cj: Create a cronjob
      --image <image:image>: Image to run
      --schedule <cron>: Cron schedule for the job
      <name> [command:command]...
    serviceaccount,sa: Create a service account
      <name>
    role: Create a role
      --verb <verb>: Verbs that apply to the resources
      --resource <resource>: Resources the rule applies to
      <name>
    clusterrole: Create a cluster role
      --verb <verb>: Verbs that apply to the resources
      --resource <resource>: Resources the rule applies to
      <name>
    rolebinding: Create a role binding
      --role <role>: Role this binding references
      --clusterrole <role>: Cluster role this binding references
      --user <name>: Usernames to bind to the role
      --group <name>: Groups to bind to the role
      --serviceaccount <namespace-and-name>: Service accounts to bind
      <name>
    clusterrolebinding: Create a cluster role binding
      --clusterrole <role>: Cluster role this binding references
      --user <name>: Usernames to bind to the role
      --group <name>: Groups to bind to the role
      --serviceaccount <namespace-and-name>: Service accounts to bind
      <name>
    ingress,ing: Create an ingress
      --rule <rule>: Rule in the format host/path=service:port
      --class <class>: Ingress class to use
      <name>
    token: Request a service account token
      --duration <duration>: Requested lifetime of the token
      <serviceaccount>
    quota: Create a resource quota
      --hard <limits>: Comma-delimited resource=quantity pairs
      <name>
    priorityclass,pc: Create a priority class
      --value <n:number>: Priority value
      <name>
    poddisruptionbudget,pdb: Create a pod disruption budget
      --selector <selector>: Label selector for the budget
      --min-available <n>: Minimum number of available pods
      <name>
  edit: Edit a resource on the server
    -f,--filename <file:path>: Edit resources defined in a file
    &use k8s_out
    &use k8s_res
  logs: Print the logs for a container in a pod
    -f,--follow: Stream the logs
    -p,--previous: Print logs of the previous container instance
    -c,--container <name>: Print logs of this container
    --all-containers: Get logs of all containers in the pod
    --tail <lines:number>: Lines of recent log file to display
    --since <duration>: Only return logs newer than a duration
    --since-time <time>: Only return logs after an RFC3339 date
    --timestamps: Include timestamps on each line
    -l,--selector <selector>: Filter pods on labels
    --prefix: Prefix each line with the pod and container name
    --max-log-requests <n:number>: Maximum concurrent logs with a selector
    <pod> [container]
  exec: Execute a command in a container
    -i,--stdin: Pass stdin to the container
    -t,--tty: Stdin is a TTY
    -c,--container <name>: Container name
    <pod> <command:command> [arg]...
  port-forward: Forward local ports to a pod
    --address <address>: Addresses to listen on
    <pod> <ports>...
  attach: Attach to a running container
    -c,--container <name>: Container name
    -i,--stdin: Pass stdin to the container
    -t,--tty: Stdin is a TTY
    <pod>
  rollout: Manage the rollout of a resource
    status: Show the status of the rollout
      -w,--watch: Watch the rollout status until it is done
      --timeout <duration>: Time to wait before ending watch
      --revision <n:number>: Pin to a specific revision
      <resource>
    history: View rollout history
      --revision <n:number>: Show details of a revision
      <resource>
    undo: Undo a previous rollout
      --to-revision <n:number>: Revision to roll back to
      <resource>
    restart: Restart a resource
      <resource>...
    pause: Mark the resource as paused
      <resource>
    resume: Resume a paused resource
      <resource>
  scale: Set a new size for a deployment or replica set
    --replicas <n:number>: The new desired number of replicas
    --current-replicas <n:number>: Precondition for current size
    -f,--filename <file:path>: Scale resources defined in a file
    -l,--selector <selector>: Filter on labels
    --all: Select all resources of the type
    <resource>...
  autoscale: Auto-scale a deployment or replica set
    --min <n:number>: Lower limit for the number of pods
    --max <n:number>: Upper limit for the number of pods
    --cpu-percent <n:number>: Target average CPU utilization
    <resource>
  expose: Expose a resource as a new Kubernetes service
    --port <port:port>: Port the service should serve on
    --target-port <port:port>: Port the service directs traffic to
    --type <type:{ClusterIP|NodePort|LoadBalancer|ExternalName}>: Type for the new service
    --name <name>: Name for the new service
    --protocol <protocol:{TCP|UDP|SCTP}>: Network protocol for the service
    --selector <selector>: Label selector for the service
    --external-ip <ip>: Additional external IP address
    <resource>
  run: Run a particular image on the cluster
    --image <image:image>: Image for the container
    --env <var>: Environment variables to set
    --port <port:port>: Port this container exposes
    -l,--labels <labels>: Comma separated labels for the pod
    --rm: Delete the pod after it exits
    -i,--stdin: Keep stdin open on the container
    -t,--tty: Allocate a TTY
    --restart <policy:{Always|OnFailure|Never}>: Restart policy for the pod
    --command: Use extra arguments as the command
    --image-pull-policy <policy:{Always|IfNotPresent|Never}>: Image pull policy
    --overrides <json>: Inline JSON override for the object
    --dry-run <mode:{none|client|server}>: Only print what would be sent
    <name> [arg]...
  top: Display resource usage of nodes or pods
    node,nodes,no: Display resource usage of nodes
      -l,--selector <selector>: Filter on labels
      --sort-by <field:{cpu|memory}>: Sort by cpu or memory
      --no-headers: Do not print headers
      [name]
    pod,pods,po: Display resource usage of pods
      -A,--all-namespaces: List pods across all namespaces
      -l,--selector <selector>: Filter on labels
      --containers: Show metrics for containers in the pod
      --sort-by <field:{cpu|memory}>: Sort by cpu or memory
      --no-headers: Do not print headers
      [name]
  config: Modify kubeconfig files
    view: Display merged kubeconfig settings
      --minify: Show only info for the current context
      --raw: Display raw byte data and sensitive data
      --flatten: Flatten the resulting kubeconfig file
      &use k8s_out
    get-contexts: Describe one or many contexts
      -o,--output <format:{name}>: Output format
      --no-headers: Do not print headers
      [context]
    current-context: Display the current context
    use-context,use: Set the current context
      <context>
    set-context: Set a context entry in kubeconfig
      --current: Modify the current context
      --namespace <namespace>: Namespace for the context
      --cluster <cluster>: Cluster for the context
      --user <user>: User for the context
      [name]
    get-clusters: Display clusters defined in kubeconfig
    get-users: Display users defined in kubeconfig
    delete-context: Delete a context from kubeconfig
      <context>
    delete-cluster: Delete a cluster from kubeconfig
      <cluster>
    delete-user: Delete a user from kubeconfig
      <user>
    rename-context: Rename a context in kubeconfig
      <old> <new>
    set-cluster: Set a cluster entry in kubeconfig
      --server <url:url>: Server address
      --certificate-authority <file:file>: Path to a CA certificate
      --insecure-skip-tls-verify: Do not verify the server certificate
      <name>
    set-credentials: Set a user entry in kubeconfig
      --token <token>: Bearer token
      --client-certificate <file:file>: Path to a client certificate
      --client-key <file:file>: Path to a client key
      --username <username>: Username for basic auth
      --password <password>: Password for basic auth
      <name>
    set: Set an individual value in kubeconfig
      <property> <value>
    unset: Unset an individual value in kubeconfig
      <property>
  cluster-info: Display cluster information
    dump: Dump relevant information for debugging
      -A,--all-namespaces: Dump all namespaces
      --output-directory <dir:dir>: Where to output the files
  explain: Get documentation for a resource
    --recursive: Print the fields of fields
    --api-version <version>: Use this API version
    <resource>
  label: Update the labels on a resource
    --overwrite: Allow labels to be overwritten
    -l,--selector <selector>: Filter on labels
    --all: Select all resources of the type
    --list: List the labels of the resource
    -f,--filename <file:path>: Label resources defined in a file
    &use k8s_res
  annotate: Update the annotations on a resource
    --overwrite: Allow annotations to be overwritten
    -l,--selector <selector>: Filter on labels
    --all: Select all resources of the type
    --list: List the annotations of the resource
    -f,--filename <file:path>: Annotate resources defined in a file
    &use k8s_res
  patch: Update fields of a resource
    -p,--patch <patch>: The patch to apply, as JSON or YAML
    --patch-file <file:file>: File containing the patch
    --type <type:{json|merge|strategic}>: Type of patch
    -f,--filename <file:path>: Patch resources defined in a file
    --dry-run <mode:{none|client|server}>: Only print what would be sent
    &use k8s_res
  replace: Replace a resource by file name or stdin
    -f,--filename <file:path>: File with the resource to replace
    --force: Delete and re-create the resource
  cp: Copy files and directories to and from containers
    -c,--container <name>: Container name
    --no-preserve: Do not preserve ownership and permissions
    <source:path> <destination:path>
  auth: Inspect authorization
    can-i: Check whether an action is allowed
      -A,--all-namespaces: Check in all namespaces
      --list: List all allowed actions
      <verb> [resource]
    whoami: Show the current subject's attributes
    reconcile: Reconcile RBAC rules from a file
      -f,--filename <file:path>: File with the RBAC objects
  drain: Drain a node in preparation for maintenance
    --ignore-daemonsets: Ignore DaemonSet-managed pods
    --delete-emptydir-data: Delete pods using emptyDir volumes
    --force: Continue even with unmanaged pods
    --grace-period <seconds:number>: Seconds given to each pod to terminate
    --timeout <duration>: Time to wait before giving up
    --pod-selector <selector>: Only evict pods matching the selector
    --disable-eviction: Delete pods instead of evicting them
    --dry-run <mode:{none|client|server}>: Only print what would be evicted
    <node>
  cordon: Mark a node as unschedulable
    -l,--selector <selector>: Filter nodes on labels
    --dry-run <mode:{none|client|server}>: Only print what would change
    <node>
  uncordon: Mark a node as schedulable
    -l,--selector <selector>: Filter nodes on labels
    --dry-run <mode:{none|client|server}>: Only print what would change
    <node>
  taint: Update the taints on one or more nodes
    --overwrite: Allow taints to be overwritten
    --all: Select all nodes in the cluster
    -l,--selector <selector>: Filter nodes on labels
    <type:{nodes|node}> <node> <taint>...
  set: Set specific features on objects
    image: Update the image of a pod template
      --all: Select all resources of the type
      -l,--selector <selector>: Filter on labels
      <resource> <container=image>...
    env: Update environment variables on a pod template
      -e,--env <var>: Environment variable to set
      --from <resource>: Import variables from a resource
      --list: List the environment variables
      -c,--containers <name>: Containers to change
      <resource> [key=value]...
    resources: Update resource requests and limits
      --limits <limits>: Resource limits, e.g. cpu=200m,memory=512Mi
      --requests <requests>: Resource requests, e.g. cpu=100m
      -c,--containers <name>: Containers to change
      <resource>
    serviceaccount,sa: Update the service account of a resource
      <resource> <serviceaccount>
    selector: Set the selector on a resource
      <resource> <selector>
    subject: Update users, groups or service accounts in a binding
      <resource>
  wait: Wait for a condition on one or many resources
    --for <condition>: Condition to wait on, e.g. condition=Ready
    --timeout <duration>: Time to wait before giving up
    -l,--selector <selector>: Filter on labels
    --all: Select all resources of the type
    -A,--all-namespaces: Wait across all namespaces
    -f,--filename <file:path>: Wait on resources defined in a file
    &use k8s_res
  diff: Diff the live version against a would-be applied version
    -f,--filename <file:path>: File, directory or URL to diff
    -k,--kustomize <dir:dir>: Process a kustomization directory
    -R,--recursive: Process the directory recursively
    --server-side: Use server-side apply
  api-resources: Print the supported API resources
    --namespaced: Only show namespaced resources
    -o,--output <format:{wide|name}>: Output format
    --api-group <group>: Limit to resources in this API group
    --verbs <verbs>: Limit to resources supporting these verbs
    --sort-by <field:{name|kind}>: Sort the list by this field
    --no-headers: Do not print headers
  api-versions: Print the supported API versions
  version: Print the client and server version information
    --client: Print only the client version
    -o,--output <format:{json|yaml}>: Output format
  debug: Create debugging sessions for workloads and nodes
    --image <image:image>: Container image for the debug container
    -i,--stdin: Keep stdin open on the container
    -t,--tty: Allocate a TTY
    -c,--container <name>: Name of the debug container
    --target <container>: Target container to share a namespace with
    --copy-to <name>: Create a copy of the target pod
    --profile <profile:{legacy|general|baseline|netadmin|restricted|sysadmin}>: Debugging profile
    <resource> [command:command]...
  proxy: Run a proxy to the Kubernetes API server
    -p,--port <port:port>: Port to run the proxy on
    --address <ip>: IP address to serve on
    --accept-hosts <regex>: Regex of hosts the proxy should accept
  kustomize: Build a kustomization target
    <dir:dir>
  events: List events
    -A,--all-namespaces: List events across all namespaces
    --for <resource>: Filter events to those about this resource
    -w,--watch: Watch for new events
    --types <types>: Only show events of these types
  certificate: Modify certificate resources
    approve: Approve a certificate signing request
      <csr>...
    deny: Deny a certificate signing request
      <csr>...
  plugin: Provides utilities for interacting with plugins
    list: List all visible plugin executables
  completion: Output shell completion code
    <shell:{bash|zsh|fish|powershell}>

helm: Kubernetes package manager
  -n,--namespace <namespace>: Namespace scope for this request
  --kube-context <context>: Kubeconfig context to use
  --kubeconfig <file:file>: Path to the kubeconfig file
  --debug: Enable verbose output
  -h,--help: Show help
  install: Install a chart
    -f,--values <file:file>: Values file to use
    --set <key=value>: Set values on the command line
    --set-string <key=value>: Set string values on the command line
    --set-file <key=path>: Set values from files
    --version <version>: Chart version constraint
    --create-namespace: Create the release namespace if missing
    --wait: Wait until all resources are ready
    --timeout <duration>: Time to wait for Kubernetes operations
    --dry-run: Simulate an install
    --atomic: Delete the installation on failure
    -g,--generate-name: Generate the release name
    --repo <url:url>: Chart repository URL
    --devel: Use development versions too
    --description <text>: Add a custom description
    --skip-crds: Do not install CRDs
    [name] <chart>
  upgrade: Upgrade a release
    -i,--install: Install the release if it does not exist
    -f,--values <file:file>: Values file to use
    --set <key=value>: Set values on the command line
    --set-string <key=value>: Set string values on the command line
    --version <version>: Chart version constraint
    --reuse-values: Reuse the last release's values
    --reset-values: Reset values to the chart defaults
    --wait: Wait until all resources are ready
    --atomic: Roll back the upgrade on failure
    --timeout <duration>: Time to wait for Kubernetes operations
    --dry-run: Simulate an upgrade
    --create-namespace: Create the release namespace if missing
    --force: Force resource updates through replacement
    --cleanup-on-fail: Delete new resources on failed upgrade
    <release> <chart>
  uninstall,un,delete,del: Uninstall a release
    --keep-history: Retain the release history
    --dry-run: Simulate an uninstall
    --wait: Wait until all resources are deleted
    --timeout <duration>: Time to wait for Kubernetes operations
    <release>...
  list,ls: List releases
    -a,--all: Show all releases without any filter
    -A,--all-namespaces: List releases across all namespaces
    -o,--output <format:{table|json|yaml}>: Output format
    -q,--short: Output short listing format
    -f,--filter <regex>: Filter releases by name
    --failed: Show failed releases
    --pending: Show pending releases
  status: Display the status of a release
    -o,--output <format:{table|json|yaml}>: Output format
    --revision <n:number>: Show the status of this revision
    --show-resources: Show the resources of the release
    <release>
  history,hist: Fetch release history
    --max <n:number>: Maximum number of revisions to show
    -o,--output <format:{table|json|yaml}>: Output format
    <release>
  rollback: Roll back a release to a previous revision
    --wait: Wait until all resources are ready
    --force: Force resource updates through replacement
    --timeout <duration>: Time to wait for Kubernetes operations
    --cleanup-on-fail: Delete new resources on failed rollback
    --dry-run: Simulate a rollback
    <release> [revision:number]
  repo: Manage chart repositories
    add: Add a chart repository
      --username <username>: Chart repository username
      --password <password>: Chart repository password
      --force-update: Replace the repository if it exists
      <name> <url:url>
    list,ls: List chart repositories
      -o,--output <format:{table|json|yaml}>: Output format
    update,up: Update information of available charts
      [repo]...
    remove,rm: Remove chart repositories
      <repo>...
    index: Generate an index file for a chart directory
      --url <url:url>: URL of the chart repository
      <dir:dir>
  search: Search for a keyword in charts
    repo: Search repositories for a keyword in charts
      -l,--versions: Show all versions
      --version <version>: Search using a semantic version constraint
      -o,--output <format:{table|json|yaml}>: Output format
      [keyword]
    hub: Search Artifact Hub for charts
      [keyword]
  pull,fetch: Download a chart from a repository
    --untar: Untar the chart after downloading
    --untardir <dir:dir>: Directory to untar the chart into
    --version <version>: Chart version constraint
    -d,--destination <dir:dir>: Directory to write the chart to
    --repo <url:url>: Chart repository URL
    <chart>
  template: Render chart templates locally
    -f,--values <file:file>: Values file to use
    --set <key=value>: Set values on the command line
    --version <version>: Chart version constraint
    --output-dir <dir:dir>: Write templates to files in this directory
    --include-crds: Include CRDs in the output
    -s,--show-only <template>: Only show manifests from these templates
    [name] <chart>
  lint: Examine a chart for possible issues
    --strict: Fail on lint warnings
    -f,--values <file:file>: Values file to use
    --set <key=value>: Set values on the command line
    [path:dir]...
  create: Create a new chart
    -p,--starter <name>: Name or path to a starter chart
    <name>
  package: Package a chart directory into an archive
    -d,--destination <dir:dir>: Location to write the chart
    --version <version>: Set the version on the chart
    --app-version <version>: Set the appVersion on the chart
    -u,--dependency-update: Update dependencies first
    <path:dir>...
  dependency,dep,dependencies: Manage a chart's dependencies
    update,up: Update charts/ based on Chart.yaml
      [chart:dir]
    build: Rebuild charts/ based on Chart.lock
      [chart:dir]
    list,ls: List the dependencies of a chart
      [chart:dir]
  get: Download extended information of a release
    all: Download all information for a release
      <release>
    values: Download the values file for a release
      -a,--all: Dump all computed values
      -o,--output <format:{table|json|yaml}>: Output format
      <release>
    manifest: Download the manifest for a release
      <release>
    notes: Download the notes for a release
      <release>
    hooks: Download all hooks for a release
      <release>
    metadata: Fetch metadata for a release
      <release>
  show,inspect: Show information of a chart
    all: Show all information of the chart
      <chart>
    chart: Show the chart's definition
      <chart>
    readme: Show the chart's README
      <chart>
    values: Show the chart's values
      <chart>
    crds: Show the chart's CRDs
      <chart>
  test: Run tests for a release
    --logs: Dump the logs from test pods
    <release>
  env: Print Helm client environment information
  version: Print the Helm version information
    --short: Print the version number only
  plugin: Install, list, or uninstall Helm plugins
    install: Install a plugin
      --version <version>: Plugin version
      <path-or-url>
    list,ls: List installed plugins
    uninstall,rm,remove: Uninstall plugins
      <plugin>...
    update,up: Update plugins
      <plugin>...
  registry: Log in to or log out from a registry
    login: Log in to a registry
      -u,--username <username>: Registry username
      -p,--password <password>: Registry password
      --password-stdin: Read the password from stdin
      <host:host>
    logout: Log out from a registry
      <host:host>
  push: Push a chart to a remote registry
    <chart:file> <remote>
  verify: Verify that a chart is signed and valid
    <path:file>
  completion: Generate shell autocompletion scripts
    <shell:{bash|zsh|fish|powershell}>

minikube: Run a local Kubernetes cluster
  -p,--profile <profile>: Name of the minikube VM or profile
  -h,--help: Show help
  start: Start a local Kubernetes cluster
    --driver <driver:{docker|podman|virtualbox|kvm2|qemu2|hyperkit|hyperv|vfkit|parallels|vmware|none|ssh}>: Driver to use
    --cpus <n>: Number of CPUs for the cluster
    --memory <size>: Amount of RAM for the cluster
    --disk-size <size>: Disk size for the cluster
    --kubernetes-version <version>: Kubernetes version to use
    -n,--nodes <n:number>: Number of nodes to spin up
    --addons <addon>: Enable these addons
    --container-runtime <runtime:{docker|containerd|cri-o}>: Container runtime to use
  stop: Stop a running local cluster
    --all: Stop all clusters
  delete: Delete a local cluster
    --all: Delete all clusters and profiles
    --purge: Delete the .minikube folder from your home
  status: Get the status of a local cluster
    -o,--output <format:{text|json}>: Output format
  dashboard: Open the Kubernetes dashboard in a browser
    --url: Display the URL instead of opening a browser
  service: Get the URL of a service
    --url: Display the URL instead of opening a browser
    list: List the URLs of services
    <service>
  addons: Enable or disable a minikube addon
    list: List all available addons
    enable: Enable an addon
      <addon>
    disable: Disable an addon
      <addon>
  ip: Retrieve the IP address of a node
  ssh: Log into the minikube environment
    -n,--node <node>: Node to SSH into
    [command:command]
  kubectl: Run a kubectl binary matching the cluster version
    [arg]...
  mount: Mount a host directory into minikube
    <mount-string>
  tunnel: Connect to LoadBalancer services
  logs: Return logs to debug a local cluster
    -f,--follow: Show only the most recent logs and follow
    -n,--length <n:number>: Number of lines to show
  config: Modify persistent configuration values
    set: Set a config value
      <property> <value>
    get: Get a config value
      <property>
    unset: Unset a config value
      <property>
    view: Display all config values
  profile: Get or list the current profiles
    list: List all minikube profiles
    [name]
  image: Manage images
    load: Load an image into minikube
      <image:image>
    ls,list: List images
    rm,remove: Remove one or more images
      <image:image>...
    build: Build a container image in minikube
      -t,--tag <name>: Tag to apply to the image
      <context:dir>
  docker-env: Point your shell at minikube's Docker daemon
    -u,--unset: Unset variables instead of setting them
  podman-env: Point your shell at minikube's Podman service
  update-context: Update the kubeconfig with the current IP
  pause: Pause Kubernetes
  unpause: Unpause Kubernetes
  node: Add, remove, or list additional nodes
    add: Add a node to the cluster
    delete: Delete a node from the cluster
      <name>
    list: List nodes
    start: Start a node
      <name>
    stop: Stop a node
      <name>
  version: Print the version of minikube

kind: Run local Kubernetes clusters using Docker
  -q,--quiet: Silence all stderr output
  -v,--verbosity <n:number>: Info log verbosity
  create: Create a cluster
    cluster: Create a local Kubernetes cluster
      -n,--name <name>: Cluster name
      --config <file:file>: Path to a kind config file
      --image <image:image>: Node Docker image to use
      --wait <duration>: Wait for the control plane to be ready
      --retain: Retain nodes for debugging if creation fails
  delete: Delete clusters
    cluster: Delete a cluster
      -n,--name <name>: Cluster name
    clusters: Delete one or more clusters by name
      -A,--all: Delete all clusters
      [name]...
  get: Get clusters, nodes or kubeconfig
    clusters: List existing kind clusters
    nodes: List existing kind nodes
      -n,--name <name>: Cluster name
    kubeconfig: Print the kubeconfig of a cluster
      -n,--name <name>: Cluster name
      --internal: Use internal addresses
  load: Load images into nodes
    docker-image: Load Docker images into nodes
      -n,--name <name>: Cluster name
      <image:image>...
    image-archive: Load an image archive into nodes
      -n,--name <name>: Cluster name
      <file:file>
  export: Export logs or kubeconfig
    logs: Export logs to a directory
      -n,--name <name>: Cluster name
      [dir:dir]
    kubeconfig: Export the kubeconfig to the default location
      -n,--name <name>: Cluster name
  build: Build a node image
    node-image: Build the node image
      [source]
  version: Print the kind CLI version

lxc @linux: Manage LXD containers and virtual machines
  --project <project>: Override the source project
  -q,--quiet: Do not show progress information
  -v,--verbose: Show all information messages
  --debug: Show all debug messages
  -h,--help: Show help
  --version: Print the version number
  launch: Create and start instances from images
    -c,--config <key=value>: Config key/value to apply
    -p,--profile <profile>: Profile to apply to the instance
    --vm: Create a virtual machine
    -e,--ephemeral: Create an ephemeral instance
    -s,--storage <pool>: Storage pool name
    -n,--network <network>: Network name
    -t,--type <type>: Instance type
    <image> [name]
  init: Create instances from images without starting them
    -c,--config <key=value>: Config key/value to apply
    -p,--profile <profile>: Profile to apply to the instance
    --vm: Create a virtual machine
    -e,--ephemeral: Create an ephemeral instance
    -s,--storage <pool>: Storage pool name
    -n,--network <network>: Network name
    <image> [name]
  list,ls: List instances
    -c,--columns <columns>: Columns to show
    -f,--format <format:{csv|json|table|yaml|compact}>: Output format
    --all-projects: Display instances from all projects
    [filter]...
  start: Start instances
    --all: Start all instances
    <instance>...
  stop: Stop instances
    -f,--force: Force the instance to stop
    --all: Stop all instances
    --timeout <seconds:number>: Time to wait for a clean shutdown
    <instance>...
  restart: Restart instances
    -f,--force: Force the instance to restart
    --all: Restart all instances
    <instance>...
  delete,rm: Delete instances and snapshots
    -f,--force: Force the removal of running instances
    -i,--interactive: Require user confirmation
    <instance>...
  exec: Execute commands in instances
    --env <key=value>: Environment variable to set
    --cwd <dir>: Directory to run the command in
    --user <uid:number>: User ID to run the command as
    -t,--force-interactive: Force pseudo-terminal allocation
    -T,--force-noninteractive: Disable pseudo-terminal allocation
    <instance> <command:command> [arg]...
  shell: Open a login shell in an instance
    <instance>
  console: Attach to instance consoles
    -t,--type <type:{console|vga}>: Type of connection
    <instance>
  file: Manage files in instances
    push: Push files into instances
      -r,--recursive: Recursively transfer files
      -p,--create-dirs: Create any directories necessary
      --mode <mode>: Set the file's permissions
      <source:path>... <target>
    pull: Pull files from instances
      -r,--recursive: Recursively transfer files
      -p,--create-dirs: Create any directories necessary
      <source>... <target:path>
    edit: Edit files in instances
      <file>
    delete,rm: Delete files in instances
      <file>...
  snapshot: Create instance snapshots
    --stateful: Include the running state of the instance
    <instance> [snapshot]
  restore: Restore instances from snapshots
    --stateful: Restore the running state
    <instance> <snapshot>
  copy,cp: Copy instances within or between servers
    --instance-only: Copy the instance without its snapshots
    -e,--ephemeral: Make the copy ephemeral
    <source> [destination]
  move,mv: Move instances within or between servers
    <source> [destination]
  info: Show instance or server information
    --show-log: Show the instance's last 100 log lines
    --resources: Show the resources available to the server
    [instance]
  config: Manage instance and server configuration options
    set: Set instance or server configuration keys
      <instance> <key=value>...
    get: Get values for configuration keys
      <instance> <key>
    show: Show instance or server configurations
      --expanded: Show the expanded configuration
      [instance]
    edit: Edit instance or server configurations as YAML
      [instance]
    unset: Unset instance or server configuration keys
      <instance> <key>
    device: Manage devices
      add: Add instance devices
        <instance> <device> <type> [key=value]...
      remove,rm: Remove instance devices
        <instance> <device>...
      list,ls: List instance devices
        <instance>
      show: Show full device configuration
        <instance>
  profile: Manage profiles
    list,ls: List profiles
    show: Show profile configurations
      <profile>
    create: Create profiles
      <profile>
    edit: Edit profile configurations as YAML
      <profile>
    delete,rm: Delete profiles
      <profile>
    copy,cp: Copy profiles
      <profile> <new-profile>
    rename,mv: Rename profiles
      <profile> <new-name>
    add: Add profiles to instances
      <instance> <profile>
    remove: Remove profiles from instances
      <instance> <profile>
    assign: Assign sets of profiles to instances
      <instance> <profiles>
  image: Manage images
    list,ls: List images
      -f,--format <format:{csv|json|table|yaml|compact}>: Output format
      [remote] [filter]...
    delete,rm: Delete images
      <image>...
    copy,cp: Copy images between servers
      --alias <alias>: New alias for the image
      --auto-update: Keep the image up to date
      <image> <remote>
    import: Import images into the image store
      --alias <alias>: New alias for the image
      <tarball:file>
    export: Export and download images
      <image> [target:path]
    info: Show useful information about images
      <image>
    alias: Manage image aliases
      create: Create aliases for existing images
        <alias> <fingerprint>
      list,ls: List image aliases
      delete,rm: Delete image aliases
        <alias>
  remote: Manage the list of remote servers
    add: Add new remote servers
      --accept-certificate: Accept the certificate without prompting
      --protocol <protocol:{lxd|simplestreams|oci}>: Server protocol
      --public: Public image server
      <name> [url:url]
    list,ls: List the available remotes
    remove,rm: Remove remotes
      <name>
    switch: Switch the default remote
      <name>
    rename,mv: Rename remotes
      <name> <new-name>
    set-url: Set the URL for the remote
      <name> <url:url>
    get-default: Show the default remote
  network: Manage and attach instances to networks
    list,ls: List available networks
    create: Create new networks
      <network> [key=value]...
    delete,rm: Delete networks
      <network>
    show: Show network configurations
      <network>
    edit: Edit network configurations as YAML
      <network>
    attach: Attach network interfaces to instances
      <network> <instance> [device] [interface]
    detach: Detach network interfaces from instances
      <network> <instance>
    list-leases: List DHCP leases
      <network>
  storage: Manage storage pools and volumes
    list,ls: List available storage pools
    create: Create storage pools
      <pool> <driver> [key=value]...
    delete,rm: Delete storage pools
      <pool>
    show: Show storage pool configurations
      <pool>
    info: Show useful information about storage pools
      <pool>
    volume: Manage storage volumes
      list,ls: List storage volumes
        <pool>
      create: Create new custom storage volumes
        <pool> <volume>
      delete,rm: Delete storage volumes
        <pool> <volume>
      attach: Attach new storage volumes to instances
        <pool> <volume> <instance> [path]
      detach: Detach storage volumes from instances
        <pool> <volume> <instance>
  project: Manage projects
    list,ls: List projects
    create: Create projects
      <project>
    delete,rm: Delete projects
      <project>
    switch: Switch the current project
      <project>
    show: Show project options
      <project>
  publish: Publish instances as images
    --alias <alias>: New alias for the image
    -f,--force: Stop the instance if it is running
    --public: Make the image public
    <instance> [remote]
  rebuild: Rebuild instances
    --empty: Rebuild as an empty instance
    -f,--force: Rebuild even if the instance is running
    [image] <instance>
  pause: Pause instances
    <instance>...
  rename: Rename instances and snapshots
    <instance> <new-name>
  query: Send a raw query to the server
    -X,--request <method>: Action, e.g. GET or POST
    -d,--data <data>: Input data
    <path>
  alias: Manage command aliases
    list,ls: List aliases
    add: Add new aliases
      <alias> <target>
    remove,rm: Remove aliases
      <alias>
  version: Show local and remote versions

virsh @linux: Manage libvirt virtual machines
  -c,--connect <uri>: Hypervisor connection URI
  -r,--readonly: Connect read-only
  -q,--quiet: Quiet mode
  -d,--debug <level:number>: Debug level
  -v,--version: Print short version
  -h,--help: Show help
  list: List domains
    --all: List inactive and active domains
    --inactive: List inactive domains
    --name: List domain names only
    --uuid: List UUIDs only
    --autostart: List domains with autostart enabled
    --persistent: List persistent domains
    --transient: List transient domains
  start: Start a previously defined inactive domain
    --console: Attach to the console after creation
    --paused: Leave the guest paused after creation
    --autodestroy: Destroy the guest when virsh disconnects
    <domain>
  shutdown: Gracefully shut down a domain
    --mode <mode:{acpi|agent|initctl|signal|paravirt}>: Shutdown mode
    <domain>
  reboot: Reboot a domain
    --mode <mode:{acpi|agent|initctl|signal|paravirt}>: Reboot mode
    <domain>
  destroy: Forcefully stop a domain
    --graceful: Terminate gracefully
    <domain>
  reset: Reset a domain
    <domain>
  suspend: Suspend a domain
    <domain>
  resume: Resume a domain
    <domain>
  dominfo: Show domain information
    <domain>
  domstate: Show domain state
    --reason: Also print the reason for the state
    <domain>
  domblklist: List all domain block devices
    --details: Show extra details
    <domain>
  domiflist: List all domain virtual interfaces
    <domain>
  domifaddr: Get network interface addresses for a domain
    --source <source:{lease|agent|arp}>: Address source
    <domain>
  dumpxml: Show the domain XML configuration
    --inactive: Show inactive defined XML
    --security-info: Include security sensitive information
    <domain>
  define: Define a domain from an XML file
    <file:file>
  undefine: Undefine a domain
    --remove-all-storage: Remove all associated storage volumes
    --nvram: Also remove any associated NVRAM file
    --managed-save: Remove the managed save image
    --snapshots-metadata: Remove all snapshot metadata
    <domain>
  create: Create a transient domain from an XML file
    --console: Attach to the console after creation
    --paused: Leave the guest paused after creation
    <file:file>
  edit: Edit the XML configuration for a domain
    <domain>
  console: Connect to the guest console
    --force: Disconnect any existing session
    <domain>
  autostart: Start a domain automatically at boot
    --disable: Disable autostarting
    <domain>
  setmem: Change the memory allocation
    --config: Affect the next boot
    --live: Affect the running domain
    <domain> <size>
  setmaxmem: Change the maximum memory limit
    --config: Affect the next boot
    <domain> <size>
  setvcpus: Change the number of virtual CPUs
    --config: Affect the next boot
    --live: Affect the running domain
    --maximum: Set the maximum vCPU limit
    <domain> <count:number>
  vcpuinfo: Show detailed domain vCPU information
    <domain>
  dommemstat: Get memory statistics for a domain
    <domain>
  attach-disk: Attach a disk device
    --persistent: Make the change persistent
    --config: Affect the next boot
    --live: Affect the running domain
    <domain> <source:file> <target>
  detach-disk: Detach a disk device
    --persistent: Make the change persistent
    <domain> <target>
  attach-interface: Attach a network interface
    --model <model>: Model type
    --mac <mac>: MAC address
    --persistent: Make the change persistent
    <domain> <type> <source>
  detach-interface: Detach a network interface
    --mac <mac>: MAC address
    --persistent: Make the change persistent
    <domain> <type>
  snapshot-create-as: Create a snapshot from a set of args
    --name <name>: Name of the snapshot
    --description <text>: Description of the snapshot
    --disk-only: Capture disk state but not VM state
    --atomic: Require atomic operation
    <domain>
  snapshot-list: List snapshots for a domain
    --tree: List snapshots in a tree
    <domain>
  snapshot-revert: Revert a domain to a snapshot
    --snapshotname <name>: Snapshot name
    --current: Revert to the current snapshot
    <domain>
  snapshot-delete: Delete a domain snapshot
    --snapshotname <name>: Snapshot name
    --current: Delete the current snapshot
    <domain>
  migrate: Migrate a domain to another host
    --live: Live migration
    --persistent: Persist the VM on the destination
    --undefinesource: Undefine the VM on the source
    --verbose: Display the progress of migration
    <domain> <desturi>
  save: Save domain state to a file
    <domain> <file:file>
  restore: Restore a domain from a saved state file
    <file:file>
  managedsave: Save domain state for restore on next start
    <domain>
  domrename: Rename an inactive domain
    <domain> <new-name>
  net-list: List networks
    --all: List inactive and active networks
  net-start: Start an inactive network
    <network>
  net-destroy: Stop a network
    <network>
  net-define: Define a network from an XML file
    <file:file>
  net-undefine: Undefine a persistent network
    <network>
  net-autostart: Autostart a network
    --disable: Disable autostarting
    <network>
  net-dumpxml: Show the network XML configuration
    <network>
  net-edit: Edit the XML configuration for a network
    <network>
  net-dhcp-leases: Print lease info for a network
    <network>
  pool-list: List storage pools
    --all: List inactive and active pools
    --details: Display extended details
  pool-start: Start an inactive storage pool
    <pool>
  pool-refresh: Refresh a storage pool
    <pool>
  pool-info: Show storage pool information
    <pool>
  vol-list: List volumes in a pool
    --details: Display extended details
    <pool>
  vol-create-as: Create a volume from a set of args
    --format <format:{raw|qcow2}>: File format type
    <pool> <name> <capacity>
  vol-delete: Delete a volume
    --pool <pool>: Pool name
    <vol>
  nodeinfo: Show node information
  version: Show version information
  uri: Print the hypervisor canonical URI
  hostname: Print the hypervisor hostname
  capabilities: Show the hypervisor capabilities
  connect: Connect or reconnect to the hypervisor
    [uri]

qemu-img: QEMU disk image utility
  -h,--help: Show help
  -V,--version: Print version information
  create: Create a new disk image
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    -o <options>: Format-specific options
    -b <backing-file:file>: Backing file for the image
    -F <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Backing file format
    -q: Quiet mode
    <filename:file> [size]
  convert: Convert an image to another format
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Source image format
    -O <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Output image format
    -c: Compress the output image
    -p: Show progress
    -o <options>: Format-specific options
    -q: Quiet mode
    <filename:file> <output:file>
  info: Show information about an image
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    --output <format:{human|json}>: Output format
    --backing-chain: Show information about the backing chain
    <filename:file>
  check: Check an image for consistency
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    -r <mode:{leaks|all}>: Repair inconsistencies
    --output <format:{human|json}>: Output format
    <filename:file>
  resize: Resize a disk image
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    --shrink: Allow shrinking the image
    --preallocation <mode:{off|metadata|falloc|full}>: Preallocation mode
    <filename:file> <size>
  snapshot: List, apply, create or delete snapshots
    -l: List all snapshots
    -c <snapshot>: Create a snapshot
    -a <snapshot>: Revert the image to a snapshot
    -d <snapshot>: Delete a snapshot
    <filename:file>
  commit: Commit changes into the backing image
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    -b <base:file>: Base image to commit into
    -p: Show progress
    <filename:file>
  rebase: Change the backing file of an image
    -f <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Image format
    -b <backing-file:file>: New backing file
    -F <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Backing file format
    -u: Unsafe mode, only change the reference
    <filename:file>
  compare: Check whether two images have the same content
    <filename1:file> <filename2:file>
  map: Dump the metadata of an image
    --output <format:{human|json}>: Output format
    <filename:file>
  measure: Calculate the file size required for a new image
    -O <format:{raw|qcow2|vmdk|vdi|vhdx|vpc|qed}>: Output image format
    --size <size>: Size of the new image
    [filename:file]
  amend: Amend format-specific options of an image
    -o <options>: Format-specific options
    <filename:file>
  bench: Run a simple image benchmark
    <filename:file>

vagrant: Build and manage virtual machine environments
  -v,--version: Print the version and exit
  -h,--help: Show help
  up: Start and provision the environment
    --provider <provider>: Back the machine with a specific provider
    --provision: Enable provisioning
    --no-provision: Disable provisioning
    --provision-with <x,y,z>: Enable only certain provisioners
    [name]
  halt: Stop the machine
    -f,--force: Force shut down
    [name]
  destroy: Stop and delete all traces of the machine
    -f,--force: Destroy without confirmation
    -g,--graceful: Gracefully power off first
    [name]
  ssh: Connect to the machine via SSH
    -c,--command <command>: Execute an SSH command directly
    [name]
  status: Output the status of the machine
    [name]
  reload: Restart the machine, loading new Vagrantfile config
    --provision: Enable provisioning
    [name]
  provision: Provision the machine
    --provision-with <x,y,z>: Enable only certain provisioners
    [name]
  suspend: Suspend the machine
    [name]
  resume: Resume a suspended machine
    [name]
  init: Initialize a new environment with a Vagrantfile
    -m,--minimal: Create a minimal Vagrantfile
    -f,--force: Overwrite an existing Vagrantfile
    [box] [url:url]
  box: Manage boxes
    add: Add a box
      --provider <provider>: Provider the box should satisfy
      --box-version <version>: Constrain the version of the box
      -f,--force: Overwrite an existing box
      <box>
    list: List installed boxes
    remove: Remove a box
      --box-version <version>: Version of the box to remove
      --all: Remove all available versions of the box
      -f,--force: Remove without confirmation
      <box>
    update: Update the box in use
      --box <box>: Update a specific box
    outdated: Check whether the box in use is outdated
      --global: Check all installed boxes
    prune: Remove old versions of installed boxes
      -n,--dry-run: Only print the boxes that would be removed
  global-status: Show the status of all Vagrant environments
    --prune: Prune invalid entries
  snapshot: Manage snapshots
    save: Take a snapshot of the machine
      <name>
    restore: Restore a snapshot
      --no-provision: Disable provisioning
      <name>
    list: List snapshots
    delete: Delete a snapshot
      <name>
    push: Push a snapshot onto the stack
    pop: Restore and delete the latest pushed snapshot
  ssh-config: Output OpenSSH config to connect to the machine
    --host <name>: Name the host for the config
    [name]
  validate: Validate the Vagrantfile
  plugin: Manage plugins
    install: Install a plugin
      <name>
    list: List installed plugins
    uninstall: Uninstall a plugin
      <name>
    update: Update installed plugins
      [name]
  port: Display information about guest port mappings
    [name]
  package: Package a running environment into a box
    --output <file:file>: Name of the output file
    --base <name>: Name of a VM in VirtualBox to package
  rdp: Connect to the machine via RDP
    [name]
  version: Print current and latest Vagrant version

terraform: Infrastructure as code tool
  -chdir: Switch directory first; use as -chdir=DIR
  -help: Show help
  -version: Show the current Terraform version
  init: Prepare the working directory for other commands
    -upgrade: Upgrade modules and plugins
    -reconfigure: Reconfigure the backend, ignoring saved config
    -migrate-state: Migrate state to the new backend
    -backend-config <value>: Backend configuration file or key=value
    -input <bool:{true|false}>: Ask for input if necessary
    -get <bool:{true|false}>: Download modules for this configuration
    -no-color: Disable color codes
  validate: Check whether the configuration is valid
    -json: Produce output in JSON format
    -no-color: Disable color codes
  plan: Show changes required by the current configuration
    -out <file:file>: Write the plan to a file
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
    -target <address>: Limit planning to this resource
    -replace <address>: Plan to replace this resource
    -destroy: Create a plan to destroy all objects
    -refresh-only: Only update state to match remote objects
    -refresh <bool:{true|false}>: Skip refreshing state when false
    -input <bool:{true|false}>: Ask for input if necessary
    -lock <bool:{true|false}>: Hold a state lock during the operation
    -lock-timeout <duration>: Duration to retry a state lock
    -parallelism <n:number>: Limit concurrent operations
    -detailed-exitcode: Return a detailed exit code
    -compact-warnings: Show warnings in a compact form
    -json: Produce machine-readable JSON output
    -no-color: Disable color codes
  apply: Create or update infrastructure
    -auto-approve: Skip interactive approval of the plan
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
    -target <address>: Limit the operation to this resource
    -replace <address>: Force replacement of this resource
    -destroy: Destroy all remote objects
    -refresh-only: Only update state to match remote objects
    -input <bool:{true|false}>: Ask for input if necessary
    -lock <bool:{true|false}>: Hold a state lock during the operation
    -lock-timeout <duration>: Duration to retry a state lock
    -parallelism <n:number>: Limit concurrent operations
    -compact-warnings: Show warnings in a compact form
    -json: Produce machine-readable JSON output
    -no-color: Disable color codes
    [plan:file]
  destroy: Destroy previously-created infrastructure
    -auto-approve: Skip interactive approval
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
    -target <address>: Limit destruction to this resource
    -lock-timeout <duration>: Duration to retry a state lock
    -parallelism <n:number>: Limit concurrent operations
    -no-color: Disable color codes
  fmt: Reformat configuration in the standard style
    -recursive: Also process files in subdirectories
    -check: Check whether the input is formatted
    -diff: Display diffs of formatting changes
    -list <bool:{true|false}>: List files whose formatting differs
    -write <bool:{true|false}>: Write the result to the source file
    [target:path]...
  show: Show the current state or a saved plan
    -json: Show the output in JSON format
    -no-color: Disable color codes
    [path:file]
  output: Show output values from your root module
    -json: Print the outputs in JSON format
    -raw: Print a single output value as a raw string
    -no-color: Disable color codes
    -state <file:file>: Path to the state file
    [name]
  state: Advanced state management
    list: List resources in the state
      -id <id>: Filter results by resource ID
      -state <file:file>: Path to a state file
      [address]...
    show: Show a resource in the state
      <address>
    mv: Move an item in the state
      -dry-run: Print what would be moved
      <source> <destination>
    rm: Remove instances from the state
      -dry-run: Print what would be removed
      <address>...
    pull: Pull current state and output to stdout
    push: Update remote state from a local state file
      -force: Write the state even if lineages differ
      <path:file>
    replace-provider: Replace provider in the state
      -auto-approve: Skip interactive approval
      <from> <to>
  import: Associate existing infrastructure with a resource
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
    -config <dir:dir>: Path to a directory of configuration files
    <address> <id>
  workspace: Workspace management
    list: List workspaces
    new: Create a new workspace
      <name>
    select: Select a workspace
      -or-create: Create the workspace if it does not exist
      <name>
    delete: Delete a workspace
      -force: Remove a non-empty workspace
      <name>
    show: Show the name of the current workspace
  providers: Show the providers required for this configuration
    lock: Write out dependency locks for the providers
      -platform <os_arch>: Target platform, e.g. linux_amd64
    mirror: Save local copies of all required provider plugins
      -platform <os_arch>: Target platform, e.g. linux_amd64
      <target-dir:dir>
    schema: Show schemas for the providers used
      -json: Print the schemas in JSON format
  graph: Generate a Graphviz graph of the steps in an operation
    -type <type:{plan|plan-refresh-only|plan-destroy|apply}>: Type of operation graph
    -draw-cycles: Highlight any cycles in the graph
  console: Try Terraform expressions at an interactive prompt
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
  taint: Mark a resource instance as not fully functional
    <address>
  untaint: Remove the tainted state from a resource instance
    <address>
  refresh: Update the state to match remote systems
    -var <name=value>: Set a value for an input variable
    -var-file <file:file>: Load variable values from a file
    -target <address>: Limit refreshing to this resource
  get: Install or upgrade remote Terraform modules
    -update: Check already-downloaded modules for updates
  login: Obtain and save credentials for a remote host
    [hostname:host]
  logout: Remove locally-stored credentials for a remote host
    [hostname:host]
  force-unlock: Release a stuck lock on the current workspace
    -force: Do not ask for input for unlock confirmation
    <lock-id>
  test: Execute integration tests for Terraform modules
    -filter <file:file>: Run only this test file
    -verbose: Print the plan or state for each run block
  version: Show the current Terraform version
    -json: Output the version information as JSON
  metadata: Metadata related commands
    functions: Show signatures of all available functions
      -json: Output in JSON format

%ansible_common:
  -i,--inventory <inventory:path>: Inventory host path or comma-separated list
  -l,--limit <pattern>: Limit selected hosts to a pattern
  -u,--user <user:user>: Connect as this user
  -b,--become: Run operations with become (sudo)
  --become-user <user:user>: Run operations as this user
  --become-method <method>: Privilege escalation method to use
  -K,--ask-become-pass: Ask for the privilege escalation password
  -k,--ask-pass: Ask for the connection password
  --private-key,--key-file <file:file>: Private key file for the connection
  -c,--connection <type>: Connection type to use, e.g. ssh or local
  -T,--timeout <seconds:number>: Connection timeout in seconds
  -e,--extra-vars <vars>: Set additional variables as key=value or @file
  -f,--forks <n:number>: Number of parallel processes
  -C,--check: Do not make changes, predict them instead
  -D,--diff: Show differences when changing files
  -v,--verbose: Verbose mode (-vvv for more)
  --vault-password-file <file:file>: Vault password file
  --ask-vault-pass: Ask for the vault password
  --vault-id <id>: Vault identity to use
  --list-hosts: List matching hosts without executing
  --version: Show the program version
  -h,--help: Show help

ansible @linux,macos: Run ad-hoc tasks on remote hosts
  &use ansible_common
  -m,--module-name <module>: Module to execute (default command)
  -a,--args <args>: Module arguments
  -o,--one-line: Condense output
  -B,--background <seconds:number>: Run asynchronously, failing after a timeout
  -P,--poll <seconds:number>: Poll interval when using -B
  -t,--tree <dir:dir>: Log output to this directory
  <pattern:host>

ansible-playbook @linux,macos: Run Ansible playbooks
  &use ansible_common
  -t,--tags <tags>: Only run plays and tasks with these tags
  --skip-tags <tags>: Skip plays and tasks with these tags
  --list-tasks: List all tasks that would be executed
  --list-tags: List all available tags
  --syntax-check: Perform a syntax check on the playbook
  --start-at-task <task>: Start the playbook at this task
  --step: Confirm each task before running it
  --flush-cache: Clear the fact cache for every host
  --force-handlers: Run handlers even if a task fails
  <playbook:file>...

ansible-galaxy @linux,macos: Manage Ansible roles and collections
  -h,--help: Show help
  --version: Show the program version
  collection: Manage Ansible collections
    install: Install collections
      -r,--requirements-file <file:file>: Requirements file to install from
      -p,--collections-path <dir:dir>: Path to install collections into
      -f,--force: Force overwriting an existing collection
      -U,--upgrade: Upgrade installed collections
      [collection]...
    list: Show installed collections
      [collection]
    init: Initialize a new collection skeleton
      --init-path <dir:dir>: Path to create the skeleton in
      <namespace.collection>
    build: Build a collection artifact
      [path:dir]
    publish: Publish a collection artifact to Galaxy
      --api-key <key>: Galaxy API key
      <artifact:file>
    download: Download collections and their dependencies
      -p,--download-path <dir:dir>: Directory to download into
      -r,--requirements-file <file:file>: Requirements file to download from
      [collection]...
    verify: Compare installed collections against the server
      [collection]...
  role: Manage Ansible roles
    install: Install roles
      -r,--role-file <file:file>: Requirements file to install from
      -p,--roles-path <dir:dir>: Path to install roles into
      -f,--force: Force overwriting an existing role
      [role]...
    list: Show installed roles
      [role]
    init: Initialize a new role skeleton
      --init-path <dir:dir>: Path to create the skeleton in
      <role>
    remove: Delete roles from roles_path
      <role>...
    search: Search the Galaxy database by tags or platforms
      [searchterm]...
    info: View details about a role
      <role>
  install: Install roles (same as role install)
    -r,--role-file <file:file>: Requirements file to install from
    -p,--roles-path <dir:dir>: Path to install roles into
    -f,--force: Force overwriting an existing role
    [role]...
  list: Show installed roles
    [role]
  init: Initialize a new role skeleton
    <role>

%vault_opts:
  --vault-id <id>: Vault identity to use
  --vault-password-file <file:file>: Vault password file
  --ask-vault-pass: Ask for the vault password

ansible-vault @linux,macos: Encrypt and decrypt Ansible data files
  -h,--help: Show help
  --version: Show the program version
  create: Create a new encrypted file
    &use vault_opts
    --encrypt-vault-id <id>: Vault ID to use for encryption
    <file:file>
  encrypt: Encrypt a YAML file
    &use vault_opts
    --output <file:file>: Output file name, - for stdout
    --encrypt-vault-id <id>: Vault ID to use for encryption
    <file:file>...
  decrypt: Decrypt an encrypted file
    &use vault_opts
    --output <file:file>: Output file name, - for stdout
    <file:file>...
  edit: Edit an encrypted file
    &use vault_opts
    <file:file>
  view: View the contents of an encrypted file
    &use vault_opts
    <file:file>...
  rekey: Re-key an encrypted file
    &use vault_opts
    --new-vault-password-file <file:file>: New vault password file
    --new-vault-id <id>: New vault identity
    <file:file>...
  encrypt_string: Encrypt a string for use in YAML
    &use vault_opts
    -n,--name <name>: Variable name
    --stdin-name <name>: Read the secret from stdin with this name
    -p,--prompt: Prompt for the string to encrypt
    --output <file:file>: Output file name, - for stdout
    [string]

%s3_transfer:
  --recursive: Operate on all files under the prefix
  --exclude <pattern>: Exclude files matching the pattern
  --include <pattern>: Do not exclude files matching the pattern
  --dryrun: Show what would happen without running it
  --quiet: Do not display operations
  --acl <acl:{private|public-read|public-read-write|authenticated-read|aws-exec-read|bucket-owner-read|bucket-owner-full-control|log-delivery-write}>: Canned ACL to apply
  --storage-class <class:{STANDARD|REDUCED_REDUNDANCY|STANDARD_IA|ONEZONE_IA|INTELLIGENT_TIERING|GLACIER|DEEP_ARCHIVE|GLACIER_IR}>: Storage class for the objects
  --sse <algorithm:{AES256|aws:kms}>: Server-side encryption
  --content-type <type>: Content type for uploaded files

aws: Amazon Web Services command line interface
  --profile <profile>: Use a profile from your credentials file
  --region <region>: Region to send requests to
  --output <format:{json|text|table|yaml|yaml-stream}>: Output format
  --query <jmespath>: JMESPath query to filter response data
  --endpoint-url <url:url>: Override the default endpoint URL
  --no-verify-ssl: Do not verify SSL certificates
  --no-paginate: Disable automatic pagination
  --no-cli-pager: Disable the output pager
  --no-sign-request: Do not sign requests
  --color <mode:{on|off|auto}>: Turn on or off color output
  --cli-read-timeout <seconds:number>: Maximum socket read time in seconds
  --cli-connect-timeout <seconds:number>: Maximum socket connect time in seconds
  --debug: Turn on debug logging
  --version: Display the version of this tool
  help: Show help
  configure: Configure credentials and settings
    list: List the current configuration data
    get: Get a configuration value
      <name>
    set: Set a configuration value
      <name> <value>
    list-profiles: List all profile names
    sso: Configure a profile for IAM Identity Center
    export-credentials: Export credentials in various formats
      --format <format:{process|env|env-no-export|powershell|windows-cmd}>: Output format
  sso: Sign in with IAM Identity Center
    login: Retrieve and cache an SSO access token
      --sso-session <name>: SSO session to log in with
      --no-browser: Do not open a browser automatically
    logout: Remove all cached SSO tokens
  s3: High-level Amazon S3 file commands
    ls: List S3 objects and common prefixes
      --recursive: List all objects under the prefix
      --human-readable: Display file sizes in human readable format
      --summarize: Display the number of objects and total size
      [path]
    cp: Copy a file or object to or from S3
      &use s3_transfer
      <source:path> <destination:path>
    mv: Move a file or object to or from S3
      &use s3_transfer
      <source:path> <destination:path>
    rm: Delete an S3 object
      --recursive: Delete all objects under the prefix
      --exclude <pattern>: Exclude objects matching the pattern
      --include <pattern>: Do not exclude objects matching the pattern
      --dryrun: Show what would be deleted
      --quiet: Do not display operations
      <path>
    sync: Sync directories and S3 prefixes
      &use s3_transfer
      --delete: Delete files absent from the source
      --exact-timestamps: Compare exact timestamps when syncing
      --size-only: Compare only file sizes when syncing
      <source:path> <destination:path>
    mb: Create an S3 bucket
      <bucket>
    rb: Delete an empty S3 bucket
      --force: Delete all objects in the bucket first
      <bucket>
    presign: Generate a pre-signed URL for an object
      --expires-in <seconds:number>: Seconds until the URL expires
      <path>
    website: Set the website configuration for a bucket
      --index-document <key>: Suffix for index documents
      --error-document <key>: Object key for error documents
      <bucket>
  s3api: Low-level Amazon S3 API operations
    list-buckets: List all buckets you own
    list-objects-v2: List objects in a bucket
      --bucket <bucket>: Bucket name
      --prefix <prefix>: Limit results to keys with this prefix
      --delimiter <char>: Character to group keys by
      --max-items <n:number>: Total number of items to return
    list-object-versions: List object versions in a bucket
      --bucket <bucket>: Bucket name
      --prefix <prefix>: Limit results to keys with this prefix
    get-object: Retrieve an object
      --bucket <bucket>: Bucket name
      --key <key>: Object key
      --version-id <id>: Version of the object
      <outfile:file>
    put-object: Add an object to a bucket
      --bucket <bucket>: Bucket name
      --key <key>: Object key
      --body <file:file>: File to upload
      --content-type <type>: Content type of the object
    head-object: Retrieve metadata of an object
      --bucket <bucket>: Bucket name
      --key <key>: Object key
    delete-object: Delete an object
      --bucket <bucket>: Bucket name
      --key <key>: Object key
      --version-id <id>: Version of the object
    copy-object: Copy an object
      --bucket <bucket>: Destination bucket name
      --key <key>: Destination object key
      --copy-source <source>: Source bucket and key
    create-bucket: Create a new bucket
      --bucket <bucket>: Bucket name
      --create-bucket-configuration <config>: Configuration, e.g. LocationConstraint
    delete-bucket: Delete an empty bucket
      --bucket <bucket>: Bucket name
    get-bucket-location: Get the region of a bucket
      --bucket <bucket>: Bucket name
    get-bucket-policy: Get the policy of a bucket
      --bucket <bucket>: Bucket name
    put-bucket-policy: Apply a policy to a bucket
      --bucket <bucket>: Bucket name
      --policy <policy>: Policy JSON or file://path
    put-bucket-versioning: Set the versioning state of a bucket
      --bucket <bucket>: Bucket name
      --versioning-configuration <config>: Versioning configuration
  ec2: Amazon Elastic Compute Cloud
    describe-instances: Describe instances
      --instance-ids <id>...: One or more instance IDs
      --filters <filter>: Filters, e.g. Name=instance-state-name,Values=running
    start-instances: Start stopped instances
      --instance-ids <id>...: One or more instance IDs
    stop-instances: Stop running instances
      --instance-ids <id>...: One or more instance IDs
      --force: Force the instances to stop
      --hibernate: Hibernate the instances
    reboot-instances: Reboot instances
      --instance-ids <id>...: One or more instance IDs
    terminate-instances: Terminate instances
      --instance-ids <id>...: One or more instance IDs
    run-instances: Launch new instances
      --image-id <ami>: AMI ID to launch
      --instance-type <type>: Instance type, e.g. t3.micro
      --count <n>: Number of instances to launch
      --key-name <name>: Name of the key pair
      --security-group-ids <id>...: Security group IDs
      --subnet-id <id>: Subnet to launch into
      --user-data <data>: User data script or file://path
      --tag-specifications <spec>: Tags to apply on launch
    describe-images: Describe AMIs
      --owners <owner>...: Filter by owner, e.g. self or amazon
      --image-ids <id>...: One or more image IDs
      --filters <filter>: Filters to apply
    describe-security-groups: Describe security groups
      --group-ids <id>...: One or more security group IDs
      --filters <filter>: Filters to apply
    authorize-security-group-ingress: Add an inbound rule to a security group
      --group-id <id>: Security group ID
      --protocol <protocol:{tcp|udp|icmp|all}>: IP protocol
      --port <port:port>: Port or port range
      --cidr <cidr>: IPv4 address range in CIDR format
    revoke-security-group-ingress: Remove an inbound rule from a security group
      --group-id <id>: Security group ID
      --protocol <protocol:{tcp|udp|icmp|all}>: IP protocol
      --port <port:port>: Port or port range
      --cidr <cidr>: IPv4 address range in CIDR format
    describe-vpcs: Describe VPCs
      --vpc-ids <id>...: One or more VPC IDs
      --filters <filter>: Filters to apply
    describe-subnets: Describe subnets
      --subnet-ids <id>...: One or more subnet IDs
      --filters <filter>: Filters to apply
    describe-key-pairs: Describe key pairs
    create-key-pair: Create a key pair
      --key-name <name>: Name for the key pair
    describe-volumes: Describe EBS volumes
      --volume-ids <id>...: One or more volume IDs
      --filters <filter>: Filters to apply
    describe-addresses: Describe Elastic IP addresses
    allocate-address: Allocate an Elastic IP address
    describe-regions: Describe available regions
    describe-availability-zones: Describe availability zones
    create-tags: Add or overwrite tags on resources
      --resources <id>...: Resource IDs to tag
      --tags <tags>: Tags, e.g. Key=Name,Value=web
    get-console-output: Get the console output of an instance
      --instance-id <id>: Instance ID
  sts: AWS Security Token Service
    get-caller-identity: Show the identity of the calling credentials
    assume-role: Get temporary credentials for a role
      --role-arn <arn>: ARN of the role to assume
      --role-session-name <name>: Identifier for the session
      --duration-seconds <n:number>: Session duration in seconds
    get-session-token: Get temporary session credentials
      --serial-number <arn>: MFA device ARN
      --token-code <code>: MFA token code
  iam: Identity and Access Management
    list-users: List IAM users
    get-user: Get information about an IAM user
      --user-name <name>: Name of the user
    create-user: Create an IAM user
      --user-name <name>: Name of the user
    delete-user: Delete an IAM user
      --user-name <name>: Name of the user
    list-roles: List IAM roles
    get-role: Get information about a role
      --role-name <name>: Name of the role
    create-role: Create a role
      --role-name <name>: Name of the role
      --assume-role-policy-document <policy>: Trust policy JSON or file://path
    attach-role-policy: Attach a managed policy to a role
      --role-name <name>: Name of the role
      --policy-arn <arn>: ARN of the policy
    attach-user-policy: Attach a managed policy to a user
      --user-name <name>: Name of the user
      --policy-arn <arn>: ARN of the policy
    list-attached-role-policies: List managed policies attached to a role
      --role-name <name>: Name of the role
    list-policies: List managed policies
      --scope <scope:{All|AWS|Local}>: Scope of policies to list
    list-groups: List IAM groups
    list-access-keys: List access keys of a user
      --user-name <name>: Name of the user
    create-access-key: Create an access key for a user
      --user-name <name>: Name of the user
  lambda: AWS Lambda
    list-functions: List Lambda functions
    get-function: Get information about a function
      --function-name <name>: Function name or ARN
    invoke: Invoke a function
      --function-name <name>: Function name or ARN
      --payload <json>: JSON input for the function
      --invocation-type <type:{RequestResponse|Event|DryRun}>: Invocation type
      --cli-binary-format <format:{base64|raw-in-base64-out}>: Binary blob format
      <outfile:file>
    create-function: Create a function
      --function-name <name>: Function name
      --runtime <runtime>: Runtime identifier, e.g. python3.12
      --role <arn>: Execution role ARN
      --handler <handler>: Function entry point
      --zip-file <file>: Deployment package as fileb://path
    update-function-code: Update a function's code
      --function-name <name>: Function name or ARN
      --zip-file <file>: Deployment package as fileb://path
      --s3-bucket <bucket>: S3 bucket of the deployment package
      --s3-key <key>: S3 key of the deployment package
    update-function-configuration: Update a function's configuration
      --function-name <name>: Function name or ARN
      --environment <env>: Environment variables
      --timeout <seconds:number>: Function timeout in seconds
      --memory-size <mb:number>: Memory in MB
    delete-function: Delete a function
      --function-name <name>: Function name or ARN
  logs: Amazon CloudWatch Logs
    tail: Tail the logs of a log group
      --follow: Keep polling for new logs
      --since <time>: Show logs since a time, e.g. 10m
      --format <format:{detailed|short|json}>: Output format
      --filter-pattern <pattern>: Only show matching events
      <group>
    describe-log-groups: List log groups
      --log-group-name-prefix <prefix>: Prefix to match
    describe-log-streams: List log streams in a group
      --log-group-name <name>: Log group name
      --order-by <field:{LogStreamName|LastEventTime}>: Sort order field
      --descending: Sort in descending order
    filter-log-events: Search log events with a filter
      --log-group-name <name>: Log group name
      --filter-pattern <pattern>: Filter pattern
      --start-time <ms:number>: Start time in epoch milliseconds
      --end-time <ms:number>: End time in epoch milliseconds
    get-log-events: Get log events from a stream
      --log-group-name <name>: Log group name
      --log-stream-name <name>: Log stream name
    create-log-group: Create a log group
      --log-group-name <name>: Log group name
    delete-log-group: Delete a log group
      --log-group-name <name>: Log group name
  cloudformation: Model and provision AWS resources
    deploy: Deploy a template
      --template-file <file:file>: Template file path
      --stack-name <name>: Stack name
      --capabilities <cap>...: Capabilities, e.g. CAPABILITY_IAM
      --parameter-overrides <params>...: Parameter overrides as key=value
      --no-execute-changeset: Create the change set without executing it
    package: Package local artifacts for a template
      --template-file <file:file>: Template file path
      --s3-bucket <bucket>: Bucket to upload artifacts to
      --output-template-file <file:file>: Output template path
    describe-stacks: Describe stacks
      --stack-name <name>: Stack name
    describe-stack-events: Describe stack events
      --stack-name <name>: Stack name
    list-stacks: List stacks
    delete-stack: Delete a stack
      --stack-name <name>: Stack name
    validate-template: Validate a template
      --template-body <body>: Template body or file://path
  cloudfront: Amazon CloudFront
    list-distributions: List distributions
    create-invalidation: Invalidate cached objects
      --distribution-id <id>: Distribution ID
      --paths <path>...: Paths to invalidate, e.g. /*
  dynamodb: Amazon DynamoDB
    list-tables: List tables
    describe-table: Describe a table
      --table-name <name>: Table name
    scan: Read every item in a table
      --table-name <name>: Table name
    query: Find items by primary key
      --table-name <name>: Table name
      --key-condition-expression <expr>: Key condition expression
      --expression-attribute-values <json>: Expression values
    get-item: Get a single item
      --table-name <name>: Table name
      --key <json>: Primary key of the item
    put-item: Create or replace an item
      --table-name <name>: Table name
      --item <json>: Attributes of the item
    delete-item: Delete an item
      --table-name <name>: Table name
      --key <json>: Primary key of the item
    create-table: Create a table
      --table-name <name>: Table name
    delete-table: Delete a table
      --table-name <name>: Table name
  ecr: Amazon Elastic Container Registry
    get-login-password: Get a password for docker login
    describe-repositories: Describe repositories
    create-repository: Create a repository
      --repository-name <name>: Repository name
    delete-repository: Delete a repository
      --repository-name <name>: Repository name
      --force: Delete even if it contains images
    list-images: List images in a repository
      --repository-name <name>: Repository name
    batch-delete-image: Delete images from a repository
      --repository-name <name>: Repository name
      --image-ids <ids>: Image IDs, e.g. imageTag=latest
  ecs: Amazon Elastic Container Service
    list-clusters: List clusters
    list-services: List services in a cluster
      --cluster <cluster>: Cluster name or ARN
    describe-services: Describe services
      --cluster <cluster>: Cluster name or ARN
      --services <service>...: Service names or ARNs
    update-service: Update a service
      --cluster <cluster>: Cluster name or ARN
      --service <service>: Service name or ARN
      --desired-count <n:number>: Number of tasks to run
      --force-new-deployment: Force a new deployment
      --task-definition <def>: Task definition to run
    list-tasks: List tasks
      --cluster <cluster>: Cluster name or ARN
      --service-name <service>: Filter by service
    describe-tasks: Describe tasks
      --cluster <cluster>: Cluster name or ARN
      --tasks <task>...: Task IDs or ARNs
    run-task: Start a new task
      --cluster <cluster>: Cluster name or ARN
      --task-definition <def>: Task definition to run
      --launch-type <type:{EC2|FARGATE|EXTERNAL}>: Launch type
    execute-command: Run a command in a container
      --cluster <cluster>: Cluster name or ARN
      --task <task>: Task ID or ARN
      --container <name>: Container name
      --command <command>: Command to run
      --interactive: Run in interactive mode
  eks: Amazon Elastic Kubernetes Service
    update-kubeconfig: Configure kubectl for a cluster
      --name <name>: Cluster name
      --alias <alias>: Alias for the context
      --role-arn <arn>: Role to assume for authentication
      --kubeconfig <file:file>: Kubeconfig file to write
    list-clusters: List clusters
    describe-cluster: Describe a cluster
      --name <name>: Cluster name
    list-nodegroups: List node groups
      --cluster-name <name>: Cluster name
  rds: Amazon Relational Database Service
    describe-db-instances: Describe DB instances
      --db-instance-identifier <id>: DB instance identifier
    start-db-instance: Start a DB instance
      --db-instance-identifier <id>: DB instance identifier
    stop-db-instance: Stop a DB instance
      --db-instance-identifier <id>: DB instance identifier
    reboot-db-instance: Reboot a DB instance
      --db-instance-identifier <id>: DB instance identifier
    create-db-snapshot: Create a DB snapshot
      --db-instance-identifier <id>: DB instance identifier
      --db-snapshot-identifier <id>: Snapshot identifier
    describe-db-snapshots: Describe DB snapshots
  route53: Amazon Route 53
    list-hosted-zones: List hosted zones
    list-resource-record-sets: List records in a hosted zone
      --hosted-zone-id <id>: Hosted zone ID
    change-resource-record-sets: Create, change or delete records
      --hosted-zone-id <id>: Hosted zone ID
      --change-batch <json>: Change batch or file://path
  secretsmanager: AWS Secrets Manager
    list-secrets: List secrets
    get-secret-value: Retrieve a secret value
      --secret-id <id>: Secret name or ARN
      --version-stage <stage>: Staging label, e.g. AWSCURRENT
    create-secret: Create a secret
      --name <name>: Secret name
      --secret-string <value>: Secret value
    put-secret-value: Store a new secret value
      --secret-id <id>: Secret name or ARN
      --secret-string <value>: Secret value
    delete-secret: Delete a secret
      --secret-id <id>: Secret name or ARN
      --force-delete-without-recovery: Delete without a recovery window
  ssm: AWS Systems Manager
    get-parameter: Get a parameter
      --name <name>: Parameter name
      --with-decryption: Decrypt SecureString values
    get-parameters-by-path: Get parameters under a path
      --path <path>: Parameter hierarchy path
      --recursive: Retrieve all nested parameters
      --with-decryption: Decrypt SecureString values
    put-parameter: Add or update a parameter
      --name <name>: Parameter name
      --value <value>: Parameter value
      --type <type:{String|StringList|SecureString}>: Parameter type
      --overwrite: Overwrite an existing parameter
    start-session: Start a Session Manager session
      --target <instance-id>: Instance to connect to
    send-command: Run a command on managed instances
      --instance-ids <id>...: Instance IDs
      --document-name <name>: SSM document, e.g. AWS-RunShellScript
      --parameters <params>: Document parameters
    describe-instance-information: List managed instances
  sns: Amazon Simple Notification Service
    list-topics: List topics
    publish: Send a message to a topic
      --topic-arn <arn>: Topic ARN
      --message <text>: Message to send
      --subject <text>: Message subject
    subscribe: Subscribe an endpoint to a topic
      --topic-arn <arn>: Topic ARN
      --protocol <protocol>: Protocol, e.g. email or sqs
      --notification-endpoint <endpoint>: Endpoint to receive messages
    create-topic: Create a topic
      --name <name>: Topic name
  sqs: Amazon Simple Queue Service
    list-queues: List queues
    get-queue-url: Get the URL of a queue
      --queue-name <name>: Queue name
    send-message: Send a message to a queue
      --queue-url <url:url>: Queue URL
      --message-body <text>: Message body
    receive-message: Receive messages from a queue
      --queue-url <url:url>: Queue URL
      --max-number-of-messages <n:number>: Maximum messages to return
      --wait-time-seconds <n:number>: Long polling wait time
    purge-queue: Delete all messages in a queue
      --queue-url <url:url>: Queue URL
    create-queue: Create a queue
      --queue-name <name>: Queue name
  acm: AWS Certificate Manager
  apigateway: Amazon API Gateway
  apigatewayv2: Amazon API Gateway V2
  amplify: AWS Amplify
  appsync: AWS AppSync
  apprunner: AWS App Runner
  athena: Amazon Athena
  autoscaling: Amazon EC2 Auto Scaling
  backup: AWS Backup
  batch: AWS Batch
  bedrock: Amazon Bedrock
  bedrock-runtime: Amazon Bedrock runtime
  ce: AWS Cost Explorer
  cloudtrail: AWS CloudTrail
  cloudwatch: Amazon CloudWatch metrics and alarms
  codeartifact: AWS CodeArtifact
  codebuild: AWS CodeBuild
  codecommit: AWS CodeCommit
  codedeploy: AWS CodeDeploy
  codepipeline: AWS CodePipeline
  cognito-idp: Amazon Cognito user pools
  comprehend: Amazon Comprehend
  configservice: AWS Config
  datasync: AWS DataSync
  efs: Amazon Elastic File System
  elasticache: Amazon ElastiCache
  elasticbeanstalk: AWS Elastic Beanstalk
  elb: Classic Elastic Load Balancing
  elbv2: Elastic Load Balancing v2 (ALB/NLB)
  emr: Amazon EMR
  events: Amazon EventBridge
  firehose: Amazon Data Firehose
  glue: AWS Glue
  guardduty: Amazon GuardDuty
  iot: AWS IoT
  kinesis: Amazon Kinesis Data Streams
  kms: AWS Key Management Service
  lightsail: Amazon Lightsail
  opensearch: Amazon OpenSearch Service
  organizations: AWS Organizations
  polly: Amazon Polly
  rekognition: Amazon Rekognition
  redshift: Amazon Redshift
  sagemaker: Amazon SageMaker
  ses: Amazon Simple Email Service
  sesv2: Amazon Simple Email Service v2
  stepfunctions: AWS Step Functions
  textract: Amazon Textract
  transcribe: Amazon Transcribe
  transfer: AWS Transfer Family
  translate: Amazon Translate
  wafv2: AWS WAF
  workspaces: Amazon WorkSpaces
  xray: AWS X-Ray

gcloud: Google Cloud command line interface
  --project <project>: Google Cloud project to use
  --account <account>: Account to use for this invocation
  --configuration <name>: Named configuration to use
  --format <format:{json|yaml|text|table|csv|value|list|default|none}>: Output format
  -q,--quiet: Disable interactive prompts
  --verbosity <level:{debug|info|warning|error|critical|none}>: Logging verbosity
  --impersonate-service-account <email>: Impersonate this service account
  --log-http: Log all HTTP requests and responses
  -h: Print a summary help
  --help: Display detailed help
  --version: Print version information
  auth: Manage authentication
    login: Authorize access with user credentials
      --no-browser: Authorize without a browser on this machine
      --update-adc: Also update Application Default Credentials
      --cred-file <file:file>: Path to an external credential file
      [account]
    list: List credentialed accounts
    revoke: Revoke access credentials
      --all: Revoke all credentialed accounts
      [account]...
    activate-service-account: Authorize with a service account
      --key-file <file:file>: Path to the private key file
      [account]
    print-access-token: Print an access token
    configure-docker: Register gcloud as a Docker credential helper
      [registries]
    application-default: Manage Application Default Credentials
      login: Acquire new user credentials for ADC
      print-access-token: Print an access token for ADC
      revoke: Revoke ADC credentials
      set-quota-project: Set the quota project for ADC
        <project>
  config: View and edit Google Cloud CLI properties
    list: List properties for the active configuration
      --all: List all set and unset properties
    get: Print the value of a property
      <property>
    get-value: Print the value of a property
      <property>
    set: Set a property
      <property> <value>
    unset: Unset a property
      <property>
    configurations: Manage named configurations
      list: List existing configurations
      create: Create a new configuration
        --activate: Activate the configuration
        <name>
      activate: Activate an existing configuration
        <name>
      delete: Delete a configuration
        <name>...
      describe: Describe a configuration
        <name>
  init: Initialize or reinitialize gcloud
    --skip-diagnostics: Do not run diagnostics
  info: Display information about the gcloud environment
  version: Print version information for components
  components: List, install, update, or remove components
    list: List the status of all components
    install: Install components
      <component>...
    update: Update all installed components
    remove: Remove components
      <component>...
  compute: Create and manipulate Compute Engine resources
    instances: Read and manipulate VM instances
      list: List VM instances
        --filter <expression>: Filter results
        --zones <zone>: Only list instances in these zones
        --limit <n:number>: Maximum number of results
      create: Create VM instances
        --zone <zone>: Zone of the instance
        --machine-type <type>: Machine type, e.g. e2-medium
        --image-family <family>: Image family for the boot disk
        --image-project <project>: Project of the image
        --boot-disk-size <size>: Size of the boot disk
        --network <network>: Network for the instance
        --subnet <subnet>: Subnet for the instance
        --tags <tags>: Network tags to apply
        --metadata <key=value>: Metadata to add
        --service-account <email>: Service account to attach
        --scopes <scopes>: Access scopes for the service account
        --preemptible: Create a preemptible instance
        <name>...
      delete: Delete VM instances
        --zone <zone>: Zone of the instance
        <name>...
      start: Start stopped VM instances
        --zone <zone>: Zone of the instance
        <name>...
      stop: Stop running VM instances
        --zone <zone>: Zone of the instance
        <name>...
      reset: Reset VM instances
        --zone <zone>: Zone of the instance
        <name>...
      describe: Describe a VM instance
        --zone <zone>: Zone of the instance
        <name>
    ssh: SSH into a VM instance
      --zone <zone>: Zone of the instance
      --command <command>: Command to run on the instance
      --tunnel-through-iap: Tunnel the connection through IAP
      --ssh-flag <flag>: Flags to pass to ssh
      <instance>
    scp: Copy files to and from VM instances
      --zone <zone>: Zone of the instance
      --recurse: Upload directories recursively
      --tunnel-through-iap: Tunnel the connection through IAP
      <source:path>... <destination:path>
    zones: List Compute Engine zones
      list: List zones
    regions: List Compute Engine regions
      list: List regions
    machine-types: Read Compute Engine machine types
      list: List machine types
    images: List and manipulate images
      list: List images
    disks: Read and manipulate persistent disks
      list: List disks
      create: Create disks
        <name>...
      delete: Delete disks
        <name>...
      snapshot: Snapshot disks
        <name>...
    firewall-rules: List, create and delete firewall rules
      list: List firewall rules
      create: Create a firewall rule
        --allow <rules>: Protocols and ports to allow, e.g. tcp:22
        --source-ranges <cidr>: Source IP ranges
        --network <network>: Network for the rule
        <name>
      delete: Delete firewall rules
        <name>...
      describe: Describe a firewall rule
        <name>
    networks: List, create and delete networks
      list: List networks
      create: Create a network
        <name>
      delete: Delete networks
        <name>...
    addresses: Read and manipulate IP addresses
      list: List addresses
  container: Deploy and manage clusters of machines for containers
    clusters: Deploy and teardown GKE clusters
      list: List existing clusters
      create: Create a cluster
        --zone <zone>: Zone of the cluster
        --region <region>: Region of the cluster
        --num-nodes <n:number>: Number of nodes per zone
        --machine-type <type>: Machine type of the nodes
        --release-channel <channel:{rapid|regular|stable|extended|None}>: Release channel
        <name>
      delete: Delete clusters
        --zone <zone>: Zone of the cluster
        --region <region>: Region of the cluster
        <name>...
      describe: Describe a cluster
        --zone <zone>: Zone of the cluster
        --region <region>: Region of the cluster
        <name>
      get-credentials: Fetch credentials for a cluster into kubeconfig
        --zone <zone>: Zone of the cluster
        --region <region>: Region of the cluster
        --internal-ip: Use the internal IP of the control plane
        <name>
      resize: Resize a cluster's node pool
        --num-nodes <n:number>: New number of nodes
        --node-pool <pool>: Node pool to resize
        <name>
      upgrade: Upgrade a cluster
        --master: Upgrade the control plane
        --cluster-version <version>: Kubernetes version to upgrade to
        <name>
    node-pools: Create and delete node pools
      list: List node pools
        --cluster <name>: Cluster name
      create: Create a node pool
        --cluster <name>: Cluster name
        <name>
      delete: Delete a node pool
        --cluster <name>: Cluster name
        <name>
  projects: Create and manage projects
    list: List projects
      --filter <expression>: Filter results
      --limit <n:number>: Maximum number of results
    describe: Show metadata for a project
      <project>
    create: Create a new project
      --name <name>: Display name of the project
      --organization <id>: Organization ID
      --folder <id>: Folder ID
      [project]
    delete: Delete a project
      <project>
    get-iam-policy: Get the IAM policy of a project
      <project>
    add-iam-policy-binding: Add an IAM policy binding
      --member <member>: Principal, e.g. user:alice@example.com
      --role <role>: Role to grant
      <project>
    remove-iam-policy-binding: Remove an IAM policy binding
      --member <member>: Principal to remove
      --role <role>: Role to revoke
      <project>
  services: List, enable and disable APIs and services
    list: List services
      --enabled: List enabled services
      --available: List available services
    enable: Enable a service
      <service>...
    disable: Disable a service
      --force: Disable even if other services depend on it
      <service>...
  run: Manage Cloud Run applications
    deploy: Create or update a Cloud Run service
      --image <image:image>: Container image to deploy
      --source <dir:dir>: Deploy from source code in this directory
      --region <region>: Region of the service
      --platform <platform:{managed|gke|kubernetes}>: Target platform
      --allow-unauthenticated: Allow unauthenticated access
      --no-allow-unauthenticated: Require authentication
      --port <port:port>: Container port to send requests to
      --memory <size>: Memory limit, e.g. 512Mi
      --cpu <cpu>: CPU limit
      --set-env-vars <vars>: Set environment variables
      --update-env-vars <vars>: Update environment variables
      --min-instances <n:number>: Minimum number of instances
      --max-instances <n:number>: Maximum number of instances
      --service-account <email>: Service account to run as
      [service]
    services: Manage Cloud Run services
      list: List services
      describe: Describe a service
        <service>
      delete: Delete a service
        <service>
      update: Update a service
        <service>
    jobs: Manage Cloud Run jobs
      list: List jobs
      create: Create a job
        <job>
      execute: Execute a job
        <job>
      delete: Delete a job
        <job>
    revisions: Manage Cloud Run revisions
      list: List revisions
  iam: Manage IAM service accounts and roles
    service-accounts: Create and manipulate service accounts
      list: List service accounts
      create: Create a service account
        --display-name <name>: Display name
        <name>
      delete: Delete a service account
        <email>
      keys: Manage service account keys
        create: Create a private key for a service account
          --iam-account <email>: Service account email
          <output:file>
        list: List keys for a service account
          --iam-account <email>: Service account email
    roles: Create and manipulate roles
      list: List roles
      describe: Describe a role
        <role>
  storage: Create and manage Cloud Storage buckets and objects
    ls: List buckets and objects
      -r,--recursive: List recursively
      -l,--long: List additional metadata
      [url]...
    cp: Upload, download or copy objects
      -r,--recursive: Copy directories recursively
      <source:path>... <destination:path>
    mv: Move or rename objects
      <source:path>... <destination:path>
    rm: Delete objects
      -r,--recursive: Delete recursively
      <url>...
    cat: Output the contents of an object
      <url>
    rsync: Synchronize the contents of two locations
      -r,--recursive: Synchronize directories recursively
      --delete-unmatched-destination-objects: Delete objects not in the source
      <source:path> <destination:path>
    buckets: Manage buckets
      list: List buckets
      create: Create a bucket
        --location <location>: Bucket location
        <url>
      delete: Delete a bucket
        <url>
      describe: Describe a bucket
        <url>
  functions: Manage Cloud Functions
    deploy: Create or update a function
      --runtime <runtime>: Runtime, e.g. python312
      --trigger-http: Trigger the function by HTTP
      --entry-point <name>: Function to execute
      --region <region>: Region of the function
      --source <dir:dir>: Source code location
      --gen2: Use 2nd gen Cloud Functions
      <name>
    list: List functions
    describe: Describe a function
      <name>
    delete: Delete a function
      <name>
    call: Trigger execution of a function
      --data <json>: JSON data to pass
      <name>
    logs: Manage function logs
      read: Display function logs
        [name]
  logging: Manage Cloud Logging
    read: Read log entries
      --limit <n:number>: Maximum number of entries
      --freshness <duration>: Only return entries newer than this
      [filter]
    logs: Manage logs
      list: List logs
  sql: Create and manage Cloud SQL databases
    instances: Manage Cloud SQL instances
      list: List instances
      describe: Describe an instance
        <instance>
      create: Create an instance
        <instance>
      delete: Delete an instance
        <instance>
      patch: Update instance settings
        <instance>
    connect: Connect to a Cloud SQL instance
      --user <user>: Database user
      <instance>
  artifacts: Manage Artifact Registry resources
    repositories: Manage repositories
      list: List repositories
      create: Create a repository
        --repository-format <format:{docker|maven|npm|python|apt|yum|go}>: Repository format
        --location <location>: Repository location
        <repository>
    docker: Manage Docker images
      images: Manage images
        list: List images
          <repository>
  app: Manage App Engine deployments
    deploy: Deploy the local code to App Engine
      [deployables:file]...
    browse: Open the application in a browser
    logs: Manage App Engine logs
      tail: Stream logs for App Engine apps
  secrets: Manage Secret Manager secrets
    list: List secrets
    create: Create a secret
      --data-file <file:file>: File containing the secret data
      <secret>
    delete: Delete a secret
      <secret>
    versions: Manage secret versions
      access: Access a secret version's data
        --secret <secret>: Secret name
        <version>
      add: Add a new secret version
        --data-file <file:file>: File containing the secret data
        <secret>
      list: List secret versions
        <secret>
  pubsub: Manage Pub/Sub topics and subscriptions
    topics: Manage topics
      list: List topics
      create: Create topics
        <topic>...
      delete: Delete topics
        <topic>...
      publish: Publish a message to a topic
        --message <text>: Message body
        <topic>
    subscriptions: Manage subscriptions
      list: List subscriptions
      create: Create subscriptions
        --topic <topic>: Topic to subscribe to
        <subscription>...
      pull: Pull messages from a subscription
        --auto-ack: Acknowledge the pulled messages
        --limit <n:number>: Maximum number of messages
        <subscription>
      delete: Delete subscriptions
        <subscription>...
  dns: Manage Cloud DNS
    managed-zones: Manage managed zones
      list: List managed zones
      describe: Describe a managed zone
        <zone>
    record-sets: Manage record sets
      list: List record sets
        --zone <zone>: Managed zone name
  builds: Create and manage builds for Cloud Build
    submit: Submit a build
      --tag <image:image>: Image to build with a Dockerfile
      --config <file:file>: Build config file
      [source:path]
    list: List builds
    log: Stream logs from a build
      --stream: Stream the logs
      <build>
  help: Search gcloud help text
    [command]...

az: Microsoft Azure command line interface
  -o,--output <format:{json|jsonc|none|table|tsv|yaml|yamlc}>: Output format
  --query <jmespath>: JMESPath query string
  --subscription <subscription>: Name or ID of the subscription
  --debug: Increase logging verbosity to show all debug logs
  --verbose: Increase logging verbosity
  --only-show-errors: Only show errors, suppressing warnings
  -h,--help: Show help
  --version: Show version information
  login: Log in to Azure
    --use-device-code: Use device code flow
    -t,--tenant <tenant>: AAD tenant to log in to
    -u,--username <username>: User name or app ID
    -p,--password <password>: Password or client secret
    --service-principal: Log in with a service principal
    --identity: Log in using a managed identity
    --allow-no-subscriptions: Log in without any subscription
    --scope <scope>: Scope to use for the login
  logout: Log out to remove access to Azure subscriptions
    --username <username>: Account user to log out
  account: Manage Azure subscription information
    list: List subscriptions for the logged in account
      --all: List all subscriptions
      --refresh: Retrieve up-to-date subscriptions from the server
    show: Get the details of a subscription
    set: Set a subscription as the current subscription
      -s,--subscription,-n,--name <subscription>: Name or ID of the subscription
    clear: Clear all subscriptions from the CLI cache
    get-access-token: Get a token for utilities to access Azure
      --resource <url:url>: Resource to get the token for
      --scope <scope>: Scope to get the token for
    list-locations: List supported regions
  group: Manage resource groups
    create: Create a new resource group
      -n,--name,-g,--resource-group <name>: Name of the resource group
      -l,--location <location>: Location of the resource group
      --tags <tags>: Space-separated tags in key=value format
    delete: Delete a resource group
      -n,--name,-g,--resource-group <name>: Name of the resource group
      -y,--yes: Do not prompt for confirmation
      --no-wait: Do not wait for the operation to finish
    list: List resource groups
    show: Get a resource group
      -n,--name,-g,--resource-group <name>: Name of the resource group
    exists: Check if a resource group exists
      -n,--name,-g,--resource-group <name>: Name of the resource group
    update: Update a resource group
      -n,--name,-g,--resource-group <name>: Name of the resource group
  vm: Manage Linux or Windows virtual machines
    create: Create an Azure virtual machine
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --image <image>: OS image name, URN or ID
      --size <size>: VM size, e.g. Standard_B2s
      --admin-username <user>: Admin account username
      --admin-password <password>: Admin account password
      --generate-ssh-keys: Generate SSH keys if missing
      --ssh-key-values <key>: SSH public key or file path
      -l,--location <location>: Location of the VM
      --public-ip-address <name>: Name of the public IP address
      --vnet-name <name>: Name of the virtual network
      --no-wait: Do not wait for the operation to finish
    list: List virtual machines
      -g,--resource-group <group>: Name of the resource group
      -d,--show-details: Show public IP, FQDN and power state
    show: Get the details of a VM
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      -d,--show-details: Show public IP, FQDN and power state
    start: Start a stopped VM
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --no-wait: Do not wait for the operation to finish
    stop: Power off a running VM
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --no-wait: Do not wait for the operation to finish
    deallocate: Deallocate a VM so it is no longer billed
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --no-wait: Do not wait for the operation to finish
    restart: Restart VMs
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --no-wait: Do not wait for the operation to finish
    delete: Delete a VM
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      -y,--yes: Do not prompt for confirmation
    resize: Update a VM's size
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --size <size>: New VM size
    open-port: Open a VM to inbound traffic on ports
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
      --port <port:port>: Port or port range to open
      --priority <n:number>: Rule priority
    list-sizes: List available sizes for VMs
      -l,--location <location>: Location
    list-ip-addresses: List IP addresses of VMs
      -n,--name <name>: Name of the virtual machine
      -g,--resource-group <group>: Name of the resource group
    image: Information on available VM images
      list: List VM images
        --all: Retrieve image list from the live service
        --offer <offer>: Image offer name
        --publisher <publisher>: Image publisher name
    run-command: Manage run commands on a VM
      invoke: Execute a run command on a VM
        -n,--name <name>: Name of the virtual machine
        -g,--resource-group <group>: Name of the resource group
        --command-id <id>: Command ID, e.g. RunShellScript
        --scripts <script>: Script lines to run
  aks: Manage Azure Kubernetes Services
    create: Create a new managed Kubernetes cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
      -c,--node-count <n:number>: Number of nodes
      -s,--node-vm-size <size>: Size of the node VMs
      --generate-ssh-keys: Generate SSH keys if missing
      -k,--kubernetes-version <version>: Kubernetes version
      -a,--enable-addons <addons>: Addons to enable
    get-credentials: Get access credentials for a cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
      -a,--admin: Get cluster administrator credentials
      --overwrite-existing: Overwrite an existing kubeconfig entry
      -f,--file <file:file>: Kubeconfig file to update
    list: List managed Kubernetes clusters
      -g,--resource-group <group>: Name of the resource group
    show: Show the details of a cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
    delete: Delete a managed Kubernetes cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
      -y,--yes: Do not prompt for confirmation
    scale: Scale the node pool of a cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
      -c,--node-count <n:number>: Number of nodes
      --nodepool-name <name>: Node pool name
    upgrade: Upgrade a cluster to a newer version
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
      -k,--kubernetes-version <version>: Kubernetes version
    start: Start a stopped cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
    stop: Stop a running cluster
      -n,--name <name>: Name of the cluster
      -g,--resource-group <group>: Name of the resource group
    get-versions: Get available Kubernetes versions
      -l,--location <location>: Location
    nodepool: Manage node pools in a cluster
      list: List node pools
      add: Add a node pool
      scale: Scale a node pool
      delete: Delete a node pool
      show: Show the details of a node pool
  storage: Manage Azure Cloud Storage resources
    account: Manage storage accounts
      create: Create a storage account
        -n,--name <name>: Storage account name
        -g,--resource-group <group>: Name of the resource group
        -l,--location <location>: Location
        --sku <sku>: Storage account SKU, e.g. Standard_LRS
        --kind <kind:{StorageV2|BlobStorage|BlockBlobStorage|FileStorage|Storage}>: Type of storage account
      list: List storage accounts
        -g,--resource-group <group>: Name of the resource group
      show: Show storage account properties
        -n,--name <name>: Storage account name
        -g,--resource-group <group>: Name of the resource group
      delete: Delete a storage account
        -n,--name <name>: Storage account name
        -g,--resource-group <group>: Name of the resource group
        -y,--yes: Do not prompt for confirmation
      show-connection-string: Get the connection string
        -n,--name <name>: Storage account name
        -g,--resource-group <group>: Name of the resource group
      keys: Manage storage account keys
        list: List the access keys
          -n,--account-name <name>: Storage account name
          -g,--resource-group <group>: Name of the resource group
    container: Manage blob storage containers
      create: Create a container
        -n,--name <name>: Container name
        --account-name <name>: Storage account name
      list: List containers
        --account-name <name>: Storage account name
      delete: Delete a container
        -n,--name <name>: Container name
        --account-name <name>: Storage account name
    blob: Manage object storage for unstructured data
      upload: Upload a file to a blob
        -f,--file <file:file>: Path of the file to upload
        -c,--container-name <name>: Container name
        -n,--name <name>: Blob name
        --account-name <name>: Storage account name
        --overwrite: Overwrite an existing blob
      download: Download a blob to a file
        -f,--file <file:file>: Path of the file to write to
        -c,--container-name <name>: Container name
        -n,--name <name>: Blob name
        --account-name <name>: Storage account name
      list: List blobs in a container
        -c,--container-name <name>: Container name
        --account-name <name>: Storage account name
        --prefix <prefix>: Filter by blob name prefix
      delete: Delete a blob
        -c,--container-name <name>: Container name
        -n,--name <name>: Blob name
        --account-name <name>: Storage account name
      upload-batch: Upload files to a container recursively
        -d,--destination <container>: Destination container
        -s,--source <dir:dir>: Directory to upload from
        --account-name <name>: Storage account name
      download-batch: Download blobs to a local directory
        -d,--destination <dir:dir>: Local directory to download to
        -s,--source <container>: Source container
        --account-name <name>: Storage account name
  acr: Manage Azure Container Registries
    login: Log in to a registry with Docker
      -n,--name <name>: Registry name
    list: List container registries
    create: Create a container registry
      -n,--name <name>: Registry name
      -g,--resource-group <group>: Name of the resource group
      --sku <sku:{Basic|Standard|Premium}>: Registry SKU
    repository: Manage repositories
      list: List repositories
        -n,--name <name>: Registry name
  webapp: Manage web apps
    list: List web apps
    create: Create a web app
    up: Create and deploy a web app from local code
    restart: Restart a web app
    log: Manage web app logs
      tail: Start live log tracing for a web app
  functionapp: Manage function apps
  keyvault: Manage KeyVault keys, secrets and certificates
    list: List key vaults
    show: Show details of a key vault
      -n,--name <name>: Key vault name
    secret: Manage secrets
      list: List secrets in a vault
        --vault-name <name>: Key vault name
      show: Get a secret
        --vault-name <name>: Key vault name
        -n,--name <name>: Secret name
      set: Create or update a secret
        --vault-name <name>: Key vault name
        -n,--name <name>: Secret name
        --value <value>: Secret value
  network: Manage Azure network resources
    vnet: Manage virtual networks
      list: List virtual networks
    nsg: Manage network security groups
      list: List network security groups
    public-ip: Manage public IP addresses
      list: List public IP addresses
  resource: Manage Azure resources
    list: List resources
      -g,--resource-group <group>: Name of the resource group
  role: Manage Azure role-based access control
    assignment: Manage role assignments
      list: List role assignments
      create: Create a role assignment
        --assignee <assignee>: Principal to assign the role to
        --role <role>: Role name or ID
        --scope <scope>: Scope of the assignment
  deployment: Manage Azure Resource Manager deployments
    group: Manage deployments at resource group level
      create: Start a deployment at resource group level
        -g,--resource-group <group>: Name of the resource group
        -f,--template-file <file:file>: Template file path
        -p,--parameters <params>: Deployment parameters
  bicep: Bicep CLI command group
    build: Build a Bicep file
      -f,--file <file:file>: Bicep file to build
    install: Install the Bicep CLI
    upgrade: Upgrade the Bicep CLI
    version: Show the installed Bicep CLI version
  containerapp: Manage Azure Container Apps
  ad: Manage Microsoft Entra ID
  sql: Manage Azure SQL databases
  cosmosdb: Manage Azure Cosmos DB accounts
  monitor: Manage the Azure Monitor service
  provider: Manage resource providers
    list: List resource providers
    register: Register a provider
      -n,--namespace <namespace>: Resource provider namespace
  extension: Manage and update CLI extensions
    add: Add an extension
      -n,--name <name>: Extension name
    list: List installed extensions
    remove: Remove an extension
      -n,--name <name>: Extension name
    update: Update an extension
      -n,--name <name>: Extension name
  ssh: SSH into Azure VMs using an ssh certificate
    vm: SSH into Azure VMs or Arc servers
      -n,--name <name>: Name of the VM
      -g,--resource-group <group>: Name of the resource group
  configure: Manage Azure CLI configuration
    --defaults <key=value>: Space-separated defaults, e.g. group=MyGroup
  upgrade: Upgrade Azure CLI and extensions
  version: Show the versions of Azure CLI modules
  interactive: Start interactive mode
  find: Find Azure CLI commands
    <query>
