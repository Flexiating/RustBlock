//! The names of the languages that suggestions offer. One ends in `(` or `()` when it is a function.
//! Those of C++ were compared with the headers of GCC 13. Left out is what programs for contests
//! don't use: wide letters, locales, atomics, the parts of coroutines, most of `type_traits`.

/// What is used every day. These come first.
pub const CPP_NAMES: &str = "\
    abs( accumulate( acos( array asin( atan( atan2( back_inserter( binary_search( bitset \
    __builtin_clz( __builtin_clzll( __builtin_ctz( __builtin_ctzll( __builtin_popcount( \
    __builtin_popcountll( ceil( cerr chrono cin copy( cos( count( count_if( cout deque distance( \
    endl equal( exp( fabs( fflush( fill( find( find_if( fixed floor( for_each( freopen( function \
    __gcd( gcd( generate( getchar() getline( greater hypot( ifstream includes( int16_t int32_t \
    int64_t int8_t ios iota( is_sorted( isalnum( isalpha( isdigit( islower( isspace( \
    istringstream isupper( iterator lcm( less list log( log10( log2( lower_bound( make_pair( \
    make_tuple( map max( max_element( memcpy( memset( merge( min( min_element( mt19937 \
    mt19937_64 multimap multiset next( next_permutation( nth_element( numeric_limits ofstream \
    ostringstream pair partial_sort( partial_sum( pow( prev( prev_permutation( printf( \
    priority_queue puts( queue reverse( rotate( round( scanf( set set_difference( \
    set_intersection( set_union( setprecision( setw( shuffle( sin( size_t sort( sqrt( \
    stable_sort( stack std stod( stoi( stoll( string stringstream strlen( swap( sync_with_stdio( \
    tan( tie( to_string( tolower( toupper( transform( trunc( tuple uint16_t uint32_t uint64_t \
    uint8_t uniform_int_distribution uniform_real_distribution unique( unordered_map \
    unordered_multiset unordered_set upper_bound( vector";

/// The rest of the library, and what GCC adds to it.
pub const CPP_MORE: &str = "\
    abort() acosh( add_const adjacent_difference( adjacent_find( advance( all all_of( any \
    any_cast any_of( apply( as_const( asinh( assert( atanh( atof( atoi( atol( atoll( \
    back_insert_iterator basic_string begin( bernoulli_distribution binary_heap_tag bind( \
    binomial_distribution bit_and bit_cast bit_ceil( bit_floor( bit_not bit_or bit_width( \
    bit_xor boolalpha bsearch( __builtin_add_overflow( __builtin_bswap32( __builtin_bswap64( \
    __builtin_clzl( __builtin_ctzl( __builtin_expect( __builtin_ffs( __builtin_ffsll( \
    __builtin_mul_overflow( __builtin_parity( __builtin_parityll( __builtin_popcountl( \
    __builtin_sub_overflow( __builtin_unreachable() byte byteswap( calloc( cbegin( cbrt( \
    cc_hash_table cend( chars_format chi_squared_distribution chunk( clamp( clock() clock_t clog \
    common_type_t complex conditional_t conj( convertible_to copy_backward( copy_if( copy_n( \
    copysign( cosh( countl_one( countl_zero( countr_one( countr_zero( crbegin( cref( crend( \
    data( dec decay_t declval default_random_engine defaultfloat difftime( discrete_distribution \
    div( divides domain_error drop( drop_while( duration duration_cast elements empty( enable_if \
    enable_if_t enable_shared_from_this end( enumerate equal_range( equal_to erase( erase_if( \
    erf( erfc( exception exchange( exclusive_scan( exit( exp2( expm1( exponential_distribution \
    false_type fclose( fdim( feof( ferror( fgetc( fgets( filesystem fill_n( filter( find_end( \
    find_first_of( find_if_not( floating_point flush fma( fmax( fmin( fmod( fopen( for_each_n( \
    format( forward forward_as_tuple( forward_list fprintf( fputc( fputs( fread( free( frexp( \
    from_chars( front_inserter( fscanf( fseek( fstream ftell( fwrite( generate_n( \
    geometric_distribution get getc( getenv( __gnu_pbds gp_hash_table greater_equal \
    has_single_bit( hash hex hexfloat high_resolution_clock holds_alternative imag( in_range \
    inclusive_scan( index_sequence initializer_list inner_product( inplace_merge( inserter( \
    int_fast16_t int_fast32_t int_fast64_t integral integral_constant internal intmax_t intptr_t \
    invalid_argument invocable invoke( invoke_result_t iostream is_arithmetic_v is_base_of_v \
    is_convertible_v is_floating_point_v is_heap( is_heap_until( is_integral is_integral_v \
    is_partitioned( is_permutation( is_pointer_v is_same is_same_v is_signed_v is_sorted_until( \
    is_unsigned_v isblank( isfinite( isinf( isnan( isprint( ispunct( istream istream_iterator \
    istreambuf_iterator isxdigit( iter_swap( iterator_traits keys labs( ldexp( ldiv( left \
    length_error lerp( less_equal lexicographical_compare( __lg( lgamma( llabs( lldiv( llrint( \
    llround( localtime( log1p( logic_error logical_and logical_not logical_or lrint( lround( \
    make_heap( make_index_sequence make_move_iterator( make_optional( make_reverse_iterator( \
    make_shared make_signed_t make_unique make_unsigned_t malloc( mem_fn( memchr( memcmp( \
    memmove( microseconds midpoint( milliseconds minmax( minmax_element( minstd_rand minus \
    mismatch( mktime( modf( modulus move( move_backward( multiplies nan( nanoseconds nearbyint( \
    negate nextafter( noboolalpha none_of( norm( normal_distribution noshowpoint noskipws \
    not_equal_to not_fn( nothrow null_type nullopt nullptr_t numbers oct optional ostream \
    ostream_iterator out_of_range overflow_error owner_less pairing_heap_tag partial_sort_copy( \
    partition( partition_copy( partition_point( path pi placeholders plus poisson_distribution \
    polar( pop_heap( popcount( ptrdiff_t push_heap( putchar( qsort( quoted( raise( rand() \
    random_device random_shuffle( range_error ranges rb_tree_tag real( realloc( reduce( ref( \
    reference_wrapper regex regex_match( regex_replace( regex_search( regular remainder( remove( \
    remove_copy( remove_copy_if( remove_cv_t remove_cvref_t remove_if( remove_pointer_t \
    remove_reference_t rename( replace( replace_copy( replace_copy_if( replace_if( reverse_copy( \
    reverse_iterator rewind( right rint( rotate_copy( rotl( rotr( runtime_error same_as sample( \
    scientific search( search_n( seconds seed_seq set_symmetric_difference( setbase( setfill( \
    setvbuf( shared_ptr shift_left( shift_right( showbase showpoint showpos signbit( sinh( size( \
    skipws sleep_for( smatch snprintf( sort_heap( sortable span splay_tree_tag sprintf( srand( \
    sscanf( ssize( stable_partition( steady_clock stof( stol( stold( stoul( stoull( strcat( \
    strchr( strcmp( strcpy( strcspn( streambuf streampos streamsize strerror( strftime( \
    string_view strncat( strncmp( strncpy( strpbrk( strrchr( strspn( strstr( strtod( strtok( \
    strtol( strtold( strtoll( strtoul( strtoull( student_t_distribution swap_ranges( system( \
    system_clock take( take_while( tanh( terminate() tgamma( this_thread thread time( time_point \
    time_t to_address( to_array( to_chars( to_underlying( transform_exclusive_scan( \
    transform_inclusive_scan( transform_reduce( tree tree_order_statistics_node_update true_type \
    tuple_cat( tuple_element_t tuple_size tuple_size_v type_identity_t uint_fast16_t \
    uint_fast32_t uint_fast64_t uintmax_t uintptr_t uninitialized_copy( uninitialized_fill( \
    unique_copy( unique_ptr unitbuf unordered_multimap unreachable() unsigned_integral uppercase \
    valarray values variant variant_size_v views visit( void_t weak_ptr ws zip(";

/// Values with a name of their own.
pub const CPP_MACROS: &str = "\
    CHAR_BIT CHAR_MAX CHAR_MIN CLOCKS_PER_SEC DBL_EPSILON DBL_MAX DBL_MIN EOF EXIT_FAILURE \
    EXIT_SUCCESS FLT_MAX FLT_MIN HUGE_VAL INFINITY INT16_MAX INT16_MIN INT32_MAX INT32_MIN \
    INT64_MAX INT64_MIN INT_MAX INT_MIN LDBL_MAX LLONG_MAX LLONG_MIN LONG_MAX LONG_MIN M_E M_PI \
    M_PI_2 M_PI_4 M_SQRT2 NAN NULL RAND_MAX SHRT_MAX SHRT_MIN UCHAR_MAX UINT16_MAX UINT32_MAX \
    UINT64_MAX UINT_MAX ULLONG_MAX ULONG_MAX USHRT_MAX stderr stdin stdout";

/// The same for Python.
pub const PYTHON_NAMES: &str = "\
    abs( all( any( append( bin( bool( chr( defaultdict( deque( dict( divmod( enumerate( filter( \
    float( frozenset( hex( input() int( isinstance( len( list( map( max( min( next( oct( open( \
    ord( pow( print( range( repr( reversed( round( set( sorted( str( sum( super() tuple( type( \
    zip(";

/// What comes after a dot there.
pub const PYTHON_MEMBERS: &str = "\
    add( append( appendleft( capitalize() clear() copy() count( difference( discard( endswith( \
    extend( find( format( get( index( insert( intersection( isalpha() isdigit() islower() \
    isupper() items() join( keys() lower() lstrip() pop() popleft() remove( replace( reverse() \
    rjust( rstrip() setdefault( sort() split() splitlines() startswith( strip() title() union( \
    update( upper() values() zfill(";

/// The members of the types, the usual ones first.
pub const MEMBERS: &[(&[&str], &str)] = &[
    (
        &["vector"],
        "\
        assign( at( back() begin() capacity() clear() data() emplace( emplace_back( empty() end() \
        erase( front() insert( pop_back() push_back( rbegin() rend() reserve( resize( \
        shrink_to_fit() size() swap( cbegin() cend() crbegin() crend() max_size()",
    ),
    (
        &["deque"],
        "\
        assign( at( back() begin() clear() emplace( emplace_back( emplace_front( empty() end() \
        erase( front() insert( pop_back() pop_front() push_back( push_front( rbegin() rend() resize( \
        shrink_to_fit() size() swap( cbegin() cend() crbegin() crend() max_size()",
    ),
    (
        &["list"],
        "\
        assign( back() begin() clear() emplace( emplace_back( emplace_front( empty() end() erase( \
        front() insert( merge( pop_back() pop_front() push_back( push_front( rbegin() remove( rend() \
        resize( reverse() size() sort( splice( swap( unique( cbegin() cend() crbegin() crend() \
        max_size() remove_if(",
    ),
    (
        &["forward_list"],
        "\
        assign( begin() clear() emplace_front( empty() end() front() merge( pop_front() push_front( \
        remove( resize( reverse() sort( swap( unique( before_begin() cbegin() cend() emplace_after( \
        erase_after( insert_after( remove_if( splice_after(",
    ),
    (
        &["array"],
        "\
        at( back() begin() data() empty() end() fill( front() rbegin() rend() size() swap( cbegin() \
        cend() crbegin() crend()",
    ),
    (
        &["string"],
        "\
        append( assign( at( back() begin() c_str() capacity() clear() compare( data() empty() end() \
        erase( find( find_first_of( find_last_of( front() insert( length() pop_back() push_back( \
        rbegin() rend() replace( reserve( resize( rfind( shrink_to_fit() size() substr( swap( \
        cbegin() cend() contains( crbegin() crend() ends_with( find_first_not_of( find_last_not_of( \
        max_size() starts_with(",
    ),
    (
        &["string_view"],
        "\
        at( back() begin() compare( data() empty() end() find( find_first_of( find_last_of( front() \
        length() rbegin() rend() rfind( size() substr( swap( cbegin() cend() contains( copy( \
        crbegin() crend() ends_with( find_first_not_of( find_last_not_of( remove_prefix( \
        remove_suffix( starts_with(",
    ),
    (
        &["span"],
        "\
        back() begin() data() empty() end() front() rbegin() rend() size() first( last( subspan(",
    ),
    (
        &["set", "multiset", "multimap"],
        "\
        begin() clear() count( emplace( empty() end() erase( find( insert( lower_bound( merge( \
        rbegin() rend() size() swap( upper_bound( cbegin() cend() contains( crbegin() crend() \
        emplace_hint( equal_range( extract( max_size()",
    ),
    (
        &["map"],
        "\
        at( begin() clear() count( emplace( empty() end() erase( find( insert( lower_bound( merge( \
        rbegin() rend() size() swap( upper_bound( cbegin() cend() contains( crbegin() crend() \
        emplace_hint( equal_range( extract( insert_or_assign( max_size() try_emplace(",
    ),
    (
        &["unordered_set", "unordered_multiset", "unordered_multimap"],
        "\
        begin() clear() count( emplace( empty() end() erase( find( insert( merge( reserve( size() \
        swap( bucket_count() cbegin() cend() contains( equal_range( extract( load_factor() \
        max_load_factor( rehash(",
    ),
    (
        &["unordered_map"],
        "\
        at( begin() clear() count( emplace( empty() end() erase( find( insert( merge( reserve( \
        size() swap( bucket_count() cbegin() cend() contains( equal_range( extract( \
        insert_or_assign( load_factor() max_load_factor( rehash( try_emplace(",
    ),
    (
        &["queue"],
        "\
        back() emplace( empty() front() pop() push( size() swap(",
    ),
    (
        &["stack", "priority_queue"],
        "\
        emplace( empty() pop() push( size() swap( top()",
    ),
    (
        &["pair"],
        "\
        first second swap(",
    ),
    (
        &["bitset"],
        "\
        all() any() count() flip( none() reset( set( size() test( to_string() to_ullong() \
        _Find_first() _Find_next( to_ulong()",
    ),
    (
        &["optional"],
        "\
        emplace( swap( value() has_value() reset() value_or(",
    ),
    (
        &["complex"],
        "\
        imag() real()",
    ),
    (
        &["valarray"],
        "\
        resize( size() swap( apply( cshift( max() min() shift( sum()",
    ),
    (
        &["unique_ptr"],
        "\
        get() reset( swap( release()",
    ),
    (
        &["shared_ptr"],
        "\
        get() reset( swap( use_count()",
    ),
    (
        &["mt19937", "mt19937_64"],
        "\
        discard( max() min() seed(",
    ),
    (
        &["uniform_int_distribution", "uniform_real_distribution"],
        "\
        a() b() max() min() param() reset()",
    ),
    (
        &["tree"],
        "\
        begin() clear() empty() end() erase( find( find_by_order( insert( lower_bound( order_of_key( \
        rbegin() rend() size() swap( upper_bound( join( split(",
    ),
    (
        &["cin", "istream"],
        "\
        clear() eof() fail() get( getline( good() peek() tie( unsetf( exceptions( gcount() ignore( \
        putback( read( seekg( setf( tellg() unget()",
    ),
    (
        &["cout", "cerr", "ostream"],
        "\
        clear() fail() fill( good() precision( tie( unsetf( width( flush() put( seekp( setf( tellp() \
        write(",
    ),
    (
        &["ifstream"],
        "\
        clear() close() eof() fail() get( getline( good() is_open() open( peek() tie( unsetf( \
        exceptions( gcount() ignore( putback( read( seekg( setf( tellg() unget()",
    ),
    (
        &["ofstream"],
        "\
        clear() close() fail() fill( good() is_open() open( precision( tie( unsetf( width( flush() \
        put( seekp( setf( tellp() write(",
    ),
    (
        &["fstream"],
        "\
        clear() close() eof() fail() fill( get( getline( good() is_open() open( peek() precision( \
        tie( unsetf( width( exceptions( flush() gcount() ignore( put( putback( read( seekg( seekp( \
        setf( tellg() tellp() unget() write(",
    ),
    (
        &["istringstream"],
        "\
        clear() eof() fail() get( getline( good() peek() tie( unsetf( exceptions( gcount() ignore( \
        putback( read( seekg( setf( str( tellg() unget()",
    ),
    (
        &["ostringstream"],
        "\
        clear() fail() fill( good() precision( tie( unsetf( width( flush() put( seekp( setf( str( \
        tellp() write(",
    ),
    (
        &["stringstream"],
        "\
        clear() eof() fail() fill( get( getline( good() peek() precision( tie( unsetf( width( \
        exceptions( flush() gcount() ignore( put( putback( read( seekg( seekp( setf( str( tellg() \
        tellp() unget() write(",
    ),
];
